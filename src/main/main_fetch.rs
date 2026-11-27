use std::sync::mpsc;

use crate::{
    app::{App, CargoAutoUpdateNote, READY_MSG},
    config::Config,
    github::FetchProgress,
    main_helpers::{make_log_line, persist_log_line_for_path, BACKGROUND_CHECKS_COMPLETED_MSG},
};
use std::path::Path;

/// Return true when the repo already holds cargo fields that were updated live in the current
/// fetch session rather than coming only from the next history-backed `Done` snapshot.
///
/// Any one of these fields being present means a later refresh must preserve the current cargo
/// state instead of overwriting it with older values.
fn has_live_cargo_state(repo: &crate::github::RepoInfo) -> bool {
    repo.cargo_install.is_some()
        || !repo.cargo_checked_at.is_empty()
        || !repo.cargo_remote_hash.is_empty()
        || !repo.cargo_remote_hash_checked_at.is_empty()
        || !repo.cargo_installed_hash.is_empty()
        || repo.cargo_check_failed
        || repo.cargo_bin_check.is_some()
}

fn merge_live_repo_state_from(
    existing: &crate::github::RepoInfo,
    incoming: &mut crate::github::RepoInfo,
) {
    if has_live_cargo_state(existing) {
        incoming.cargo_install = existing.cargo_install;
        incoming.cargo_checked_at = existing.cargo_checked_at.clone();
        incoming.cargo_remote_hash = existing.cargo_remote_hash.clone();
        incoming.cargo_remote_hash_checked_at = existing.cargo_remote_hash_checked_at.clone();
        incoming.cargo_installed_hash = existing.cargo_installed_hash.clone();
        incoming.cargo_check_failed = existing.cargo_check_failed;
        incoming.cargo_bin_check = existing.cargo_bin_check;
    }
}

/// Merge cargo fields that were updated live after the current refresh started.
///
/// The incoming `Done` snapshot is built from history loaded at refresh start. If cargo checks or
/// cargo polling update the live app state before that snapshot is applied, the older history-backed
/// values would otherwise overwrite newer cargo fields. This merge preserves only the cargo fields
/// that already became live in the current app state.
fn merge_live_repo_state(
    existing_repos: &[crate::github::RepoInfo],
    incoming_repos: &mut [crate::github::RepoInfo],
) {
    for incoming in incoming_repos {
        if let Some(existing) = existing_repos
            .iter()
            .find(|repo| repo.name == incoming.name)
        {
            merge_live_repo_state_from(existing, incoming);
        }
    }
}

pub(crate) fn drain_fetch_channel(
    app: &mut App,
    fetch_rx: &mut Option<mpsc::Receiver<FetchProgress>>,
) {
    drain_fetch_channel_for_log_path(app, fetch_rx, &Config::log_path());
}

pub(crate) fn drain_fetch_channel_for_log_path(
    app: &mut App,
    fetch_rx: &mut Option<mpsc::Receiver<FetchProgress>>,
    log_path: &Path,
) {
    while let Some(result) = fetch_rx.as_ref().map(mpsc::Receiver::try_recv) {
        match result {
            Ok(FetchProgress::Log(msg)) => {
                persist_log_line_for_path(app, log_path, make_log_line(&msg))
            }
            Ok(FetchProgress::FetchRetry(msg)) => app.fetch_retry = msg,
            Ok(FetchProgress::BackgroundChecksCompleted) => persist_log_line_for_path(
                app,
                log_path,
                make_log_line(BACKGROUND_CHECKS_COMPLETED_MSG),
            ),
            Ok(FetchProgress::BeginRepoRefresh(repo_names)) => {
                app.set_issue_pr_pending_repos(repo_names);
            }
            Ok(FetchProgress::BeginLocalRefresh(repo_names)) => {
                app.add_pending_local_repos(repo_names);
                app.set_bg_task_progress("lcl", 0, app.pending_local_repos.len());
            }
            Ok(FetchProgress::BeginCargoRefresh(repo_names)) => {
                app.clear_cargo_auto_update_notes_for_recheck(&repo_names);
                app.add_pending_cargo_repos(repo_names);
                app.set_bg_task_progress("cgo", 0, app.pending_cargo_repos.len());
            }
            Ok(FetchProgress::PhaseProgress { tag, cur, total }) => {
                app.set_bg_task_progress(tag, cur, total);
            }
            Ok(FetchProgress::RepoUpdate(repo)) => {
                let mut repo = *repo;
                let repo_name = repo.name.clone();
                if let Some(repo_idx) = app
                    .repos
                    .iter()
                    .position(|existing| existing.name == repo_name)
                {
                    let existing = app.repos[repo_idx].clone();
                    merge_live_repo_state_from(&existing, &mut repo);
                    app.repos[repo_idx] = repo;
                }
                app.finish_issue_pr_refresh(&repo_name);
            }
            Ok(FetchProgress::CheckingRepo(name)) => {
                if name.is_empty() {
                    app.checking_repos.clear();
                } else {
                    app.checking_repos.insert(name);
                }
            }
            Ok(FetchProgress::ExistenceUpdate {
                name,
                local_status,
                tracking_status,
                has_local_git,
                staging_files,
                local_head_hash,
                readme_ja,
                readme_ja_cat,
                readme_ja_badge,
                readme_ja_badge_cat,
                pages,
                pages_cat,
                deepwiki,
                deepwiki_cat,
                wf_workflows,
                wf_cat,
                release,
            }) => {
                let mut release_ng_changed = false;
                if let Some(r) = app.repos.iter_mut().find(|r| r.name == name) {
                    release_ng_changed = r.release.is_ng() != release.is_ng();
                    r.release = *release;
                    r.local_status = local_status;
                    r.tracking_status = tracking_status;
                    r.has_local_git = has_local_git;
                    r.staging_files = staging_files;
                    r.local_head_hash = local_head_hash;
                    r.readme_ja = readme_ja;
                    r.readme_ja_checked_at = readme_ja_cat;
                    r.readme_ja_badge = readme_ja_badge;
                    r.readme_ja_badge_checked_at = readme_ja_badge_cat;
                    r.pages = pages;
                    r.pages_checked_at = pages_cat;
                    r.deepwiki = deepwiki;
                    r.deepwiki_checked_at = deepwiki_cat;
                    r.wf_workflows = wf_workflows;
                    r.wf_checked_at = wf_cat;
                }
                if release_ng_changed {
                    app.rebuild_rows_keep_selection();
                }
                app.finish_pending_local_repo(&name);
                app.checking_repos.remove(&name);
            }
            Ok(FetchProgress::CargoUpdate { name, fields }) => {
                if let Some(r) = app.repos.iter_mut().find(|r| r.name == name) {
                    fields.apply_to(r);
                }
                app.finish_pending_cargo_repo(&name);
                app.refresh_cargo_ng();
            }
            Ok(FetchProgress::RequestAutoUpdateLaunch(request)) => {
                app.set_cargo_auto_update_note(&request.name, CargoAutoUpdateNote::Updating);
                app.queue_auto_update_launch(request);
            }
            Ok(FetchProgress::AutoUpdateSkipped { name, reason }) => {
                app.set_cargo_auto_update_note(&name, CargoAutoUpdateNote::Skipped(reason));
            }
            // 最後の CargoUpdate の時点では、その repo を自動 update するかがまだ決まっていない。
            // 自動 update 中の repo を自動表示から外すため、判断が出揃うこの時点で開く。
            Ok(FetchProgress::CargoChecksSettled) => {
                app.request_cargo_ng_auto_open();
            }
            Ok(FetchProgress::Done(Ok((repos, rl)))) => {
                let mut repos = repos;
                merge_live_repo_state(&app.repos, &mut repos);
                app.repos = repos;
                app.rate_limit = Some(rl);
                app.rebuild_rows();
                app.clear_issue_pr_pending_repos();
                app.loading = false;
                app.fetch_error = None;
                app.fetch_retry = None;
                app.status_msg = String::from(READY_MSG);
                // Do NOT set fetch_rx = None here:
                // phase 3 (CheckingRepo / ExistenceUpdate) messages come after Done.
                // Keep draining until Disconnected.
            }
            Ok(FetchProgress::Done(Err(e))) => {
                let detail = format!("{e:#}");
                persist_log_line_for_path(
                    app,
                    log_path,
                    make_log_line(&format!("repo 一覧の取得に失敗: {detail}")),
                );
                app.fetch_error = Some(detail);
                app.fetch_retry = None;
                app.bg_tasks.clear();
                app.checking_repos.clear();
                app.clear_issue_pr_pending_repos();
                app.clear_pending_local_repos();
                app.clear_pending_cargo_repos();
                app.loading = false;
                app.status_msg = format!("Error: {e}");
                *fetch_rx = None;
                break;
            }
            Err(mpsc::TryRecvError::Empty) => break,
            Err(mpsc::TryRecvError::Disconnected) => {
                *fetch_rx = None;
                app.fetch_retry = None;
                app.bg_tasks.clear();
                app.checking_repos.clear();
                app.clear_issue_pr_pending_repos();
                app.clear_pending_local_repos();
                app.clear_pending_cargo_repos();
                break;
            }
        }
    }
}

#[cfg(test)]
#[path = "main_fetch_tests.rs"]
mod tests;
