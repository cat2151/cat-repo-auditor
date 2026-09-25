use super::support::{make_config, make_repo};
use super::*;
use crate::app::cargo_ng::collect_cargo_ng_items;
use crate::app::CargoAutoUpdateNote;
use crate::github::AutoUpdateSkipReason;
use std::collections::HashMap;

fn app_with(repos: Vec<RepoInfo>) -> App {
    let mut app = App::new(make_config());
    app.repos = repos;
    app.rebuild_rows();
    app
}

fn ng_repo(name: &str) -> RepoInfo {
    let mut repo = make_repo(name);
    repo.cargo_bin_check = Some(false);
    repo.cargo_installed_hash = String::from("4ecf42e931e9dc3af0dd89bd53351676a2899a23");
    repo.cargo_remote_hash = String::from("47049c0fe70d57e233d8943a4abab5bf780621bc");
    repo
}

fn ok_repo(name: &str) -> RepoInfo {
    let mut repo = make_repo(name);
    repo.cargo_bin_check = Some(true);
    repo.cargo_installed_hash = String::from("47049c0fe70d57e233d8943a4abab5bf780621bc");
    repo.cargo_remote_hash = String::from("47049c0fe70d57e233d8943a4abab5bf780621bc");
    repo
}

#[test]
fn collect_cargo_ng_items_picks_only_binary_reported_stale_repos() {
    let repos = vec![ok_repo("ok-repo"), ng_repo("ng-repo"), make_repo("plain")];
    let items = collect_cargo_ng_items(&repos, &HashMap::new(), true);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "ng-repo");
    assert_eq!(
        items[0].installed_hash,
        "4ecf42e931e9dc3af0dd89bd53351676a2899a23"
    );
    assert_eq!(
        items[0].remote_hash,
        "47049c0fe70d57e233d8943a4abab5bf780621bc"
    );
    assert_eq!(items[0].note, None);
}

#[test]
fn auto_open_skips_repos_being_auto_updated() {
    let mut app = app_with(vec![ng_repo("updating"), ng_repo("self-repo")]);
    app.set_cargo_auto_update_note("updating", CargoAutoUpdateNote::Updating);
    app.set_cargo_auto_update_note(
        "self-repo",
        CargoAutoUpdateNote::Skipped(AutoUpdateSkipReason::SelfRepo),
    );

    app.request_cargo_ng_auto_open();
    assert!(app.try_auto_open_cargo_ng());

    let names: Vec<&str> = app.cargo_ng_items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, vec!["self-repo"]);
}

#[test]
fn auto_open_does_nothing_when_every_ng_repo_is_being_auto_updated() {
    let mut app = app_with(vec![ng_repo("updating")]);
    app.set_cargo_auto_update_note("updating", CargoAutoUpdateNote::Updating);

    app.request_cargo_ng_auto_open();
    assert!(!app.try_auto_open_cargo_ng());
    assert!(!app.show_cargo_ng);
    assert!(!app.cargo_ng_auto_open_pending);
}

#[test]
fn auto_open_only_happens_when_requested() {
    let mut app = app_with(vec![ng_repo("ng-repo")]);
    assert!(!app.try_auto_open_cargo_ng());

    app.request_cargo_ng_auto_open();
    assert!(app.try_auto_open_cargo_ng());
    app.close_cargo_ng();
    assert!(!app.try_auto_open_cargo_ng());
}

#[test]
fn auto_open_waits_for_other_overlays_to_close() {
    let mut app = app_with(vec![ng_repo("ng-repo")]);
    app.show_help = true;
    app.request_cargo_ng_auto_open();
    assert!(!app.try_auto_open_cargo_ng());
    assert!(!app.show_cargo_ng);

    app.show_help = false;
    assert!(app.try_auto_open_cargo_ng());
}

#[test]
fn auto_opened_overlay_closes_once_every_update_resolves() {
    let mut app = app_with(vec![ng_repo("a"), ng_repo("b")]);
    app.request_cargo_ng_auto_open();
    assert!(app.try_auto_open_cargo_ng());
    assert_eq!(app.cargo_ng_items.len(), 2);

    app.repos[0] = ok_repo("a");
    app.resolve_cargo_auto_update("a");
    assert!(app.show_cargo_ng);
    assert_eq!(app.cargo_ng_items.len(), 1);

    app.repos[1] = ok_repo("b");
    app.resolve_cargo_auto_update("b");
    assert!(!app.show_cargo_ng);
}

#[test]
fn manually_opened_overlay_lists_updating_repos_and_stays_open_when_empty() {
    let mut app = app_with(vec![ng_repo("updating")]);
    app.set_cargo_auto_update_note("updating", CargoAutoUpdateNote::Updating);
    app.open_cargo_ng_from_repos();
    assert_eq!(app.cargo_ng_items.len(), 1);
    assert_eq!(
        app.cargo_ng_items[0].note,
        Some(CargoAutoUpdateNote::Updating)
    );

    app.repos[0] = ok_repo("updating");
    app.resolve_cargo_auto_update("updating");
    assert!(app.show_cargo_ng);
    assert!(app.cargo_ng_items.is_empty());
}

#[test]
fn unresolved_update_is_reported_again_after_the_overlay_was_closed() {
    let mut app = app_with(vec![ng_repo("updating")]);
    app.set_cargo_auto_update_note("updating", CargoAutoUpdateNote::Updating);
    app.request_cargo_ng_auto_open();
    assert!(!app.try_auto_open_cargo_ng());

    app.report_cargo_auto_update_unresolved("updating", CargoAutoUpdateNote::UnresolvedAfterUpdate);
    assert!(app.try_auto_open_cargo_ng());
    assert_eq!(
        app.cargo_ng_items[0].note,
        Some(CargoAutoUpdateNote::UnresolvedAfterUpdate)
    );
}

#[test]
fn recheck_clears_old_notes_but_keeps_updating() {
    let mut app = app_with(vec![ng_repo("updating"), ng_repo("failed")]);
    app.set_cargo_auto_update_note("updating", CargoAutoUpdateNote::Updating);
    app.set_cargo_auto_update_note("failed", CargoAutoUpdateNote::LaunchFailed);

    app.clear_cargo_auto_update_notes_for_recheck(&[
        String::from("updating"),
        String::from("failed"),
    ]);

    assert_eq!(
        app.cargo_auto_update_notes.get("updating"),
        Some(&CargoAutoUpdateNote::Updating)
    );
    assert!(!app.cargo_auto_update_notes.contains_key("failed"));
}

#[test]
fn jump_to_selected_cargo_ng_moves_the_cursor_and_closes() {
    let mut app = app_with(vec![ok_repo("ok-repo"), ng_repo("ng-repo")]);
    app.open_cargo_ng_from_repos();
    assert_eq!(app.cargo_ng_items.len(), 1);

    app.jump_to_selected_cargo_ng();
    assert!(!app.show_cargo_ng);
    assert_eq!(
        app.selected_repo().map(|repo| repo.name.as_str()),
        Some("ng-repo")
    );
}

#[test]
fn cargo_ng_move_stays_in_range() {
    let mut app = app_with(vec![ng_repo("a"), ng_repo("b")]);
    app.open_cargo_ng_from_repos();
    app.cargo_ng_move_down(10);
    assert_eq!(app.cargo_ng_selected, 1);
    app.cargo_ng_move_up(10);
    assert_eq!(app.cargo_ng_selected, 0);
}
