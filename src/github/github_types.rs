use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IssueOrPr {
    pub title: String,
    pub updated_at: String,
    pub updated_at_raw: String,
    pub number: u64,
    pub repo_full: String,
    pub is_pr: bool,
    pub closes_issue: Option<u64>,
}

impl IssueOrPr {
    pub fn url(&self) -> String {
        let kind = if self.is_pr { "pull" } else { "issues" };
        format!(
            "https://github.com/{}/{}/{}",
            self.repo_full, kind, self.number
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoInfo {
    pub name: String,
    pub full_name: String,
    pub updated_at: String,
    pub updated_at_raw: String,
    pub open_issues: u64,
    pub open_prs: u64,
    pub is_private: bool,
    pub local_status: LocalStatus,
    /// Relationship between local HEAD and its configured upstream.
    #[serde(default)]
    pub tracking_status: GitTrackingStatus,
    pub has_local_git: bool,
    pub staging_files: Vec<String>,
    #[serde(default)]
    pub local_head_hash: String,
    pub issues: Vec<IssueOrPr>,
    pub prs: Vec<IssueOrPr>,
    /// README.ja.md existence. None = unchecked.
    #[serde(default)]
    pub readme_ja: Option<bool>,
    /// updated_at_raw when readme_ja was last checked
    #[serde(default)]
    pub readme_ja_checked_at: String,

    /// README.ja.md contains a self-referencing badge/link ("README.ja.md" text in the file)
    #[serde(default)]
    pub readme_ja_badge: Option<bool>,
    /// local HEAD hash when readme_ja_badge was last checked
    #[serde(default)]
    pub readme_ja_badge_checked_at: String,

    #[serde(default)]
    pub pages: Option<bool>,
    #[serde(default)]
    pub pages_checked_at: String,

    #[serde(default)]
    pub deepwiki: Option<bool>,
    #[serde(default)]
    pub deepwiki_checked_at: String,

    /// None = repo not found in .crates2.json, or latest cargo check failed.
    /// Use `cargo_check_failed` to distinguish failure from not installed.
    /// Some(true) = installed hash == remote main HEAD, Some(false) = stale against upstream
    #[serde(default)]
    pub cargo_install: Option<bool>,
    /// local git HEAD hash when cargo_install was last checked (cargo cache only)
    #[serde(default)]
    pub cargo_checked_at: String,
    /// remote main branch HEAD hash from GitHub (used for cargo hash display/comparison)
    #[serde(default)]
    pub cargo_remote_hash: String,
    /// updated_at_raw when cargo_remote_hash was last checked
    #[serde(default)]
    pub cargo_remote_hash_checked_at: String,
    /// installed commit hash. binary self-report (`<bin> check` の embedded) が取れた場合は
    /// その値、取れなかった場合のみ cargo checkout 由来の値になる。
    #[serde(default)]
    pub cargo_installed_hash: String,
    /// true when the latest cargo check could not resolve current installed/remote hashes.
    #[serde(default)]
    pub cargo_check_failed: bool,
    /// installed binary の `check` サブコマンドが返した result 行。
    /// Some(true)=up-to-date, Some(false)=update available, None=未取得または判定不能。
    ///
    /// checkout HEAD は cargo が fetch しただけで remote に追いつくため、実バイナリが
    /// 置き換わったかを表さない。この self-report が Some のときは常にそちらを優先する。
    #[serde(default)]
    pub cargo_bin_check: Option<bool>,

    /// Required workflow yml files are present in .github/workflows/
    #[serde(default)]
    pub wf_workflows: Option<bool>,
    /// local HEAD hash when wf_workflows was last checked
    #[serde(default)]
    pub wf_checked_at: String,

    /// GitHub の pushedAt・updatedAt・default branch を連結した値。
    /// `release.workflow_checked_at` と食い違ったら release workflow の有無を再確認する。
    #[serde(default)]
    pub release_workflow_key: String,
    #[serde(default)]
    pub release: ReleaseCheck,
}

/// release 系 workflow の有無と、その最新 run。
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ReleaseCheck {
    /// release 系 workflow が定義されているか。None = 未確認。
    pub workflow: Option<bool>,
    /// workflow を確認したときの `RepoInfo::release_workflow_key`
    pub workflow_checked_at: String,
    /// 最新の release 系 run。None = workflow が無い・run が無い・未取得。
    pub run: Option<ReleaseRun>,
}

impl ReleaseCheck {
    pub fn is_ng(&self) -> bool {
        self.run.as_ref().is_some_and(ReleaseRun::is_ng)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseRun {
    pub workflow_name: String,
    pub event: String,
    pub status: String,
    pub conclusion: String,
    /// JST に整形済みの更新時刻
    pub updated_at: String,
    pub html_url: String,
}

impl ReleaseRun {
    /// 完了済みで、失敗系の conclusion。`cancelled` は手動キャンセルもあるので NG にしない。
    pub fn is_ng(&self) -> bool {
        self.status == "completed"
            && matches!(
                self.conclusion.as_str(),
                "failure" | "timed_out" | "startup_failure"
            )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum LocalStatus {
    Conflict,
    Modified,
    Pullable,
    Clean,
    Staging,
    Other,
    NotFound,
    NoGit,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum GitTrackingStatus {
    /// Tracking state has not been checked yet or could not be determined.
    #[default]
    Unknown,
    Synced,
    Ahead {
        commits: u64,
    },
    Behind {
        commits: u64,
    },
    Diverged {
        ahead: u64,
        behind: u64,
    },
    NoUpstream,
}

impl GitTrackingStatus {
    pub fn needs_push_attention(&self) -> bool {
        matches!(
            self,
            Self::Ahead { .. } | Self::Diverged { .. } | Self::NoUpstream
        )
    }
}

impl std::fmt::Display for LocalStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LocalStatus::Conflict => write!(f, "conflict"),
            LocalStatus::Modified => write!(f, "modified"),
            LocalStatus::Pullable => write!(f, "pullable"),
            LocalStatus::Clean => write!(f, "clean"),
            LocalStatus::Staging => write!(f, "staging"),
            LocalStatus::Other => write!(f, "other"),
            LocalStatus::NotFound => write!(f, "-"),
            LocalStatus::NoGit => write!(f, "no-git"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimit {
    pub remaining: u64,
    pub limit: u64,
    pub reset_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoUpdateLaunchRequest {
    pub name: String,
    pub full_name: String,
    pub cargo_install: Option<bool>,
    pub installed_hash: String,
    pub remote_hash: String,
}

/// 自動 update を起動しなかった理由。NG 一覧で、手作業が要る理由として見せる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoUpdateSkipReason {
    /// cat-repo-auditor 自身は自動 update しない。
    SelfRepo,
    /// recheck で installed hash を取得できなかった。
    RecheckFailed,
}

/// 1 repo 分の cargo check 結果。`RepoInfo` の cargo_* フィールドへそのまま反映する。
///
/// worker --> UI --> history と同じ組を持ち回るため、まとめて 1 つの型にしている。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CargoCheckFields {
    pub cargo_install: Option<bool>,
    pub cargo_checked_at: String,
    pub cargo_remote_hash: String,
    pub cargo_remote_hash_checked_at: String,
    pub cargo_installed_hash: String,
    pub cargo_check_failed: bool,
    pub cargo_bin_check: Option<bool>,
}

impl CargoCheckFields {
    /// cargo check の結果を repo に反映する。
    pub fn apply_to(&self, repo: &mut RepoInfo) {
        repo.cargo_install = self.cargo_install;
        repo.cargo_checked_at = self.cargo_checked_at.clone();
        repo.cargo_remote_hash = self.cargo_remote_hash.clone();
        repo.cargo_remote_hash_checked_at = self.cargo_remote_hash_checked_at.clone();
        repo.cargo_installed_hash = self.cargo_installed_hash.clone();
        repo.cargo_check_failed = self.cargo_check_failed;
        repo.cargo_bin_check = self.cargo_bin_check;
    }
}

pub enum FetchProgress {
    Log(String),
    /// repo 一覧を取り直している最中の案内。`None` は取り直しが終わったこと。
    FetchRetry(Option<String>),
    BackgroundChecksCompleted,
    /// Reset issue/PR pending state for the next repo refresh pass.
    BeginRepoRefresh(Vec<String>),
    /// Reset local-status pending state for repos whose local check is about to run.
    BeginLocalRefresh(Vec<String>),
    /// Reset cargo pending state for repos whose cargo check is about to run.
    BeginCargoRefresh(Vec<String>),
    /// Structured progress for background task display: (tag, cur, total)
    /// tag examples: "gh↓", "scan", "pull", "lcl", "chk"
    PhaseProgress {
        tag: &'static str,
        cur: usize,
        total: usize,
    },
    /// Incremental repo snapshot from GitHub fetch so the UI can clear issue/PR spinners per repo.
    RepoUpdate(Box<RepoInfo>),
    /// Signal that a specific repo is currently being checked (for UI feedback)
    CheckingRepo(String),
    /// Incremental update per repo after phase-3 checks
    ExistenceUpdate {
        name: String,
        local_status: LocalStatus,
        tracking_status: GitTrackingStatus,
        has_local_git: bool,
        staging_files: Vec<String>,
        local_head_hash: String,
        readme_ja: Option<bool>,
        readme_ja_cat: String,
        readme_ja_badge: Option<bool>,
        readme_ja_badge_cat: String,
        pages: Option<bool>,
        pages_cat: String,
        deepwiki: Option<bool>,
        deepwiki_cat: String,
        wf_workflows: Option<bool>,
        wf_cat: String,
        release: Box<ReleaseCheck>,
    },
    /// Incremental cargo-only update that can arrive independently of other checks.
    CargoUpdate {
        name: String,
        fields: CargoCheckFields,
    },
    RequestAutoUpdateLaunch(AutoUpdateLaunchRequest),
    AutoUpdateSkipped {
        name: String,
        reason: AutoUpdateSkipReason,
    },
    /// 全 repo の cargo check と、それに続く自動 update の起動判断が出揃った。
    CargoChecksSettled,
    Done(anyhow::Result<(Vec<RepoInfo>, RateLimit)>),
}
