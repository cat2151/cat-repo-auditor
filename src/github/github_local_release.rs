use crate::github::{ReleaseCheck, ReleaseRun};
use std::process::Command;

const RELEASE_WORKFLOWS_QUERY: &str = r#"if any(.workflows[]?; (((.name // "") + " " + (.path // "")) | test("release"; "i"))) then "HAS_RELEASE_WORKFLOW"
else "NO_RELEASE_WORKFLOW"
end"#;

const RELEASE_RUNS_QUERY: &str = r#"if (.workflow_runs | length) == 0 then "EMPTY_PAGE"
else
  (first(.workflow_runs[] | select((((.name // "") + " " + (.path // "")) | test("release"; "i")) or .event == "release")) // null) as $run
  | if $run == null then "NO_MATCH"
    else [$run.name, $run.event, $run.head_branch, ($run.status // "unknown"), ($run.conclusion // "-"), $run.updated_at, $run.html_url] | @tsv
    end
end"#;

/// release 系 workflow の有無と最新 run を確認する。
///
/// workflow の有無は `workflow_key` が変わったときだけ問い合わせる。run は schedule 起動で
/// push 無しに結果が変わるので毎回問い合わせる。API が失敗した項目は `prev` の値を残す。
pub(crate) fn check_release(
    owner: &str,
    repo: &str,
    workflow_key: &str,
    prev: &ReleaseCheck,
) -> ReleaseCheck {
    let full_name = format!("{owner}/{repo}");
    let (workflow, workflow_checked_at) =
        if prev.workflow.is_some() && prev.workflow_checked_at == workflow_key {
            (prev.workflow, prev.workflow_checked_at.clone())
        } else {
            match fetch_has_release_workflow(&full_name) {
                Some(has) => (Some(has), workflow_key.to_string()),
                None => (prev.workflow, prev.workflow_checked_at.clone()),
            }
        };
    let run = match workflow {
        Some(true) => match fetch_latest_release_run(&full_name) {
            Ok(run) => run,
            Err(()) => prev.run.clone(),
        },
        Some(false) => None,
        None => prev.run.clone(),
    };
    ReleaseCheck {
        workflow,
        workflow_checked_at,
        run,
    }
}

fn fetch_has_release_workflow(full_name: &str) -> Option<bool> {
    let endpoint = format!("repos/{full_name}/actions/workflows?per_page=100");
    let output = gh_output(&[
        "api",
        "--paginate",
        "--jq",
        RELEASE_WORKFLOWS_QUERY,
        &endpoint,
    ])?;
    Some(
        output
            .lines()
            .any(|line| line.trim() == "HAS_RELEASE_WORKFLOW"),
    )
}

/// `Ok(None)` = release 系 run が1件も無い。`Err` = 問い合わせ失敗。
fn fetch_latest_release_run(full_name: &str) -> Result<Option<ReleaseRun>, ()> {
    let mut page = 1;
    loop {
        let endpoint = format!("repos/{full_name}/actions/runs?per_page=100&page={page}");
        let output = gh_output(&["api", "--jq", RELEASE_RUNS_QUERY, &endpoint]).ok_or(())?;
        match parse_release_runs_page(output.trim()) {
            RunsPage::Empty => return Ok(None),
            RunsPage::NoMatch => page += 1,
            RunsPage::Found(run) => return Ok(Some(run)),
            RunsPage::Unexpected => return Err(()),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RunsPage {
    Empty,
    NoMatch,
    Found(ReleaseRun),
    Unexpected,
}

pub(crate) fn parse_release_runs_page(line: &str) -> RunsPage {
    match line {
        "EMPTY_PAGE" => return RunsPage::Empty,
        "NO_MATCH" => return RunsPage::NoMatch,
        _ => {}
    }
    let fields: Vec<&str> = line.split('\t').collect();
    let [name, event, _branch, status, conclusion, updated_at, html_url] = fields[..] else {
        return RunsPage::Unexpected;
    };
    let Some(updated_at) = format_jst(updated_at) else {
        return RunsPage::Unexpected;
    };
    RunsPage::Found(ReleaseRun {
        workflow_name: name.to_string(),
        event: event.to_string(),
        status: status.to_string(),
        conclusion: conclusion.to_string(),
        updated_at,
        html_url: html_url.to_string(),
    })
}

fn format_jst(timestamp: &str) -> Option<String> {
    let timestamp = chrono::DateTime::parse_from_rfc3339(timestamp).ok()?;
    let jst = chrono::FixedOffset::east_opt(9 * 60 * 60)?;
    Some(
        timestamp
            .with_timezone(&jst)
            .format("%Y-%m-%d %H:%M JST")
            .to_string(),
    )
}

fn gh_output(args: &[&str]) -> Option<String> {
    let output = Command::new("gh").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

#[cfg(test)]
#[path = "github_local_release_tests.rs"]
mod tests;
