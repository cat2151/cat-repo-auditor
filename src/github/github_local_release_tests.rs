use super::*;

#[test]
fn parse_release_runs_page_reads_tsv_and_formats_jst() {
    let line = "Release\tschedule\tmain\tcompleted\tfailure\t2026-11-25T16:38:01Z\thttps://example.invalid/runs/1";
    assert_eq!(
        parse_release_runs_page(line),
        RunsPage::Found(ReleaseRun {
            workflow_name: String::from("Release"),
            event: String::from("schedule"),
            status: String::from("completed"),
            conclusion: String::from("failure"),
            updated_at: String::from("2026-11-26 01:38 JST"),
            html_url: String::from("https://example.invalid/runs/1"),
        })
    );
}

#[test]
fn parse_release_runs_page_distinguishes_markers_and_garbage() {
    assert_eq!(parse_release_runs_page("EMPTY_PAGE"), RunsPage::Empty);
    assert_eq!(parse_release_runs_page("NO_MATCH"), RunsPage::NoMatch);
    assert_eq!(parse_release_runs_page("a\tb"), RunsPage::Unexpected);
}

#[test]
fn check_release_reuses_cached_absence_without_querying() {
    let prev = ReleaseCheck {
        workflow: Some(false),
        workflow_checked_at: String::from("key-a"),
        run: None,
    };
    assert_eq!(check_release("owner", "repo", "key-a", &prev), prev);
}
