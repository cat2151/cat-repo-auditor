use super::*;

fn has_separator_label<F>(rows: &[RepoRow], matches_label: F) -> bool
where
    F: Fn(&str) -> bool,
{
    rows.iter().any(|r| {
        if let RepoRow::Separator(label) = r {
            matches_label(label)
        } else {
            false
        }
    })
}

// ── build_rows ────────────────────────────────────────────────────────────────

#[test]
fn build_rows_pins_push_attention_repos_in_warning_group() {
    let mut normal = make_repo("normal");
    normal.open_prs = 1;
    let mut ahead = make_repo("ahead");
    ahead.tracking_status = crate::github::GitTrackingStatus::Ahead { commits: 2 };
    let mut no_upstream = make_repo("no-upstream");
    no_upstream.is_private = true;
    no_upstream.tracking_status = crate::github::GitTrackingStatus::NoUpstream;

    let rows = build_rows(&[normal, ahead, no_upstream]);

    assert!(matches!(
        rows.first(),
        Some(RepoRow::Separator(label)) if label == PUSH_WARNING_GROUP_LABEL
    ));
    assert!(matches!(rows.get(1), Some(RepoRow::Repo(1))));
    assert!(matches!(rows.get(2), Some(RepoRow::Repo(2))));
    assert!(matches!(rows.get(3), Some(RepoRow::Repo(0))));
    assert_eq!(
        rows.iter()
            .filter(|row| matches!(row, RepoRow::Repo(_)))
            .count(),
        3,
        "warning repos must not be duplicated in their normal groups"
    );
}

fn release_run(status: &str, conclusion: &str) -> crate::github::ReleaseRun {
    crate::github::ReleaseRun {
        workflow_name: String::from("Release"),
        event: String::from("schedule"),
        status: status.to_string(),
        conclusion: conclusion.to_string(),
        updated_at: String::new(),
        html_url: String::new(),
    }
}

#[test]
fn build_rows_puts_release_ng_group_above_push_group_without_duplicates() {
    let normal = make_repo("normal");
    let mut ahead = make_repo("ahead");
    ahead.tracking_status = crate::github::GitTrackingStatus::Ahead { commits: 1 };
    let mut release_ng = make_repo("release-ng");
    release_ng.release.run = Some(release_run("completed", "failure"));
    let mut both = make_repo("both");
    both.tracking_status = crate::github::GitTrackingStatus::Ahead { commits: 1 };
    both.release.run = Some(release_run("completed", "timed_out"));

    let rows = build_rows(&[normal, ahead, release_ng, both]);

    assert!(matches!(&rows[0], RepoRow::Separator(l) if l == RELEASE_WARNING_GROUP_LABEL));
    assert!(matches!(rows[1], RepoRow::Repo(2)));
    assert!(matches!(rows[2], RepoRow::Repo(3)));
    assert!(matches!(&rows[3], RepoRow::Separator(l) if l == PUSH_WARNING_GROUP_LABEL));
    assert!(matches!(rows[4], RepoRow::Repo(1)));
    assert_eq!(
        rows.iter()
            .filter(|row| matches!(row, RepoRow::Repo(_)))
            .count(),
        4,
        "a repo must appear only in its first matching group"
    );
}

#[test]
fn release_ng_is_only_completed_failure_like_conclusions() {
    for conclusion in ["failure", "timed_out", "startup_failure"] {
        assert!(release_run("completed", conclusion).is_ng(), "{conclusion}");
    }
    for conclusion in ["success", "cancelled", "skipped", "-"] {
        assert!(
            !release_run("completed", conclusion).is_ng(),
            "{conclusion}"
        );
    }
    assert!(!release_run("in_progress", "failure").is_ng());
}

#[test]
fn build_rows_single_group_no_separator() {
    // Repos with open_prs=1 land in group 0; when all repos are in the same
    // group (group 0) build_rows must not insert any separator.
    let mut a = make_repo("a");
    a.open_prs = 1;
    let mut b = make_repo("b");
    b.open_prs = 1;
    let repos = vec![a, b];
    let rows = build_rows(&repos);
    let sep_count = rows
        .iter()
        .filter(|r| matches!(r, RepoRow::Separator(_)))
        .count();
    let repo_count = rows
        .iter()
        .filter(|r| matches!(r, RepoRow::Repo(_)))
        .count();
    assert_eq!(
        sep_count, 0,
        "no separator expected when all repos are in group 0"
    );
    assert_eq!(repo_count, 2);
}

#[test]
fn build_rows_no_open_prs_repos_get_separator() {
    // Repos with open_issues>0 but open_prs=0 land in group 1 ("no open PRs")
    // and get a separator.
    let mut with_pr = make_repo("has-pr");
    with_pr.open_prs = 1;
    let mut no_pr = make_repo("no-pr");
    no_pr.open_issues = 1;

    let repos = vec![with_pr, no_pr];
    let rows = build_rows(&repos);
    let sep_count = rows
        .iter()
        .filter(|r| matches!(r, RepoRow::Separator(_)))
        .count();
    assert_eq!(
        sep_count, 1,
        "expected one separator between open-PR and no-PR groups"
    );
    // separator label should contain "no open PRs"
    let has_label = rows.iter().any(|r| {
        if let RepoRow::Separator(label) = r {
            label.contains("no open PRs")
        } else {
            false
        }
    });
    assert!(has_label, "separator label should mention 'no open PRs'");
}

#[test]
fn build_rows_private_repos_get_separator() {
    let mut private_repo = make_repo("private");
    private_repo.is_private = true;
    let mut public_repo = make_repo("public");
    public_repo.open_prs = 1; // group 0 (open PRs)

    let repos = vec![public_repo, private_repo];
    let rows = build_rows(&repos);
    let sep_count = rows
        .iter()
        .filter(|r| matches!(r, RepoRow::Separator(_)))
        .count();
    // entering the private group should insert a separator
    assert_eq!(
        sep_count, 1,
        "expected one separator between public and private groups"
    );
    let has_label = has_separator_label(&rows, |label| label.to_lowercase().contains("private"));
    assert!(has_label, "separator label should mention 'private'");
}

#[test]
fn build_rows_not_found_repos_get_separator() {
    let mut not_found = make_repo("missing");
    not_found.local_status = LocalStatus::NotFound;
    let mut found = make_repo("present");
    found.open_prs = 1;

    let repos = vec![found, not_found];
    let rows = build_rows(&repos);
    let sep_count = rows
        .iter()
        .filter(|r| matches!(r, RepoRow::Separator(_)))
        .count();
    assert_eq!(
        sep_count, 1,
        "expected exactly one separator for NotFound group"
    );
    let has_label = has_separator_label(&rows, |label| label.contains("no local clone"));
    assert!(
        has_label,
        "separator label should mention 'no local clone' for NotFound repos"
    );
}

#[test]
fn build_rows_preserves_repo_indices() {
    let repos = vec![make_repo("a"), make_repo("b"), make_repo("c")];
    let rows = build_rows(&repos);
    let indices: Vec<usize> = rows
        .iter()
        .filter_map(|r| {
            if let RepoRow::Repo(i) = r {
                Some(*i)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(indices.len(), 3);
    // indices must be valid indices into repos
    for i in &indices {
        assert!(*i < repos.len());
    }
}

// ── build_detail_items ────────────────────────────────────────────────────────

#[test]
fn build_detail_items_issue_only() {
    let mut repo = make_repo("a");
    repo.issues = vec![
        make_issue(1, "bug", "owner/a"),
        make_issue(2, "feat", "owner/a"),
    ];
    let items = build_detail_items(&repo);
    assert_eq!(items.len(), 2);
    assert!(!items[0].is_pr);
    assert!(!items[1].is_pr);
}

#[test]
fn build_detail_items_standalone_pr() {
    let mut repo = make_repo("a");
    repo.prs = vec![make_pr(10, "pr", "owner/a", None)];
    let items = build_detail_items(&repo);
    assert_eq!(items.len(), 1);
    assert!(items[0].is_pr);
    assert!(!items[0].is_child);
}

#[test]
fn build_detail_items_pr_linked_to_issue_appears_as_child() {
    let mut repo = make_repo("a");
    repo.issues = vec![make_issue(1, "bug", "owner/a")];
    repo.prs = vec![make_pr(2, "fix bug", "owner/a", Some(1))];
    let items = build_detail_items(&repo);
    // issue first, then its PR child
    assert_eq!(items.len(), 2);
    assert!(!items[0].is_pr);
    assert_eq!(items[0].number, 1);
    assert!(items[1].is_pr);
    assert!(items[1].is_child);
    assert_eq!(items[1].number, 2);
}

#[test]
fn build_detail_items_pr_closes_nonexistent_issue_is_standalone() {
    let mut repo = make_repo("a");
    // PR closes issue 99, but issue 99 is not in repo.issues
    repo.prs = vec![make_pr(5, "stale fix", "owner/a", Some(99))];
    let items = build_detail_items(&repo);
    assert_eq!(items.len(), 1);
    assert!(items[0].is_pr);
    assert!(
        !items[0].is_child,
        "should be standalone since issue 99 is not open"
    );
}

#[test]
fn build_detail_items_multiple_prs_for_one_issue() {
    let mut repo = make_repo("a");
    repo.issues = vec![make_issue(1, "big bug", "owner/a")];
    repo.prs = vec![
        make_pr(3, "fix attempt 1", "owner/a", Some(1)),
        make_pr(2, "fix attempt 2", "owner/a", Some(1)),
    ];
    let items = build_detail_items(&repo);
    // issue + 2 child PRs
    assert_eq!(items.len(), 3);
    assert!(!items[0].is_pr);
    // child PRs are sorted by number
    assert!(items[1].is_child);
    assert_eq!(items[1].number, 2);
    assert!(items[2].is_child);
    assert_eq!(items[2].number, 3);
}

#[test]
fn build_detail_items_empty_repo() {
    let repo = make_repo("empty");
    let items = build_detail_items(&repo);
    assert!(items.is_empty());
}
