//! cgo が NG（installed binary が古い）な repo をまとめて見せる overlay の状態。
//!
//! 自動で開くのは「人の手が要る NG」があるときだけ。自動 update 中の repo は数分で解決するので
//! 自動表示には含めず、update しても解決しなかったときに改めて開く。
//! 中身は開いた時点の snapshot ではなく repo の状態から作り直す。snapshot のままだと、
//! 解決済みの repo が一覧に残り続ける。

use std::collections::HashMap;

use super::App;
use crate::github::{AutoUpdateSkipReason, RepoInfo};
use crate::ui::RepoRow;

/// 自動 update から見た NG repo の状態。一覧の行に理由として添える。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CargoAutoUpdateNote {
    /// update を起動し、polling で置き換わりを待っている。
    Updating,
    /// update 後の polling が時間切れになっても remote hash と一致しなかった。
    UnresolvedAfterUpdate,
    LaunchFailed,
    Skipped(AutoUpdateSkipReason),
}

/// overlay の 1 行分。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CargoNgItem {
    pub name: String,
    pub full_name: String,
    /// 実行バイナリが自己申告した commit hash。
    pub installed_hash: String,
    pub remote_hash: String,
    pub note: Option<CargoAutoUpdateNote>,
}

/// cgo が NG の repo を、左ペインと同じ並び順で集める。
///
/// `include_updating` が false のときは自動 update 中の repo を除く。
pub(crate) fn collect_cargo_ng_items(
    repos: &[RepoInfo],
    notes: &HashMap<String, CargoAutoUpdateNote>,
    include_updating: bool,
) -> Vec<CargoNgItem> {
    repos
        .iter()
        .filter(|repo| repo.cargo_bin_check == Some(false))
        .filter_map(|repo| {
            let note = notes.get(&repo.name).copied();
            if !include_updating && note == Some(CargoAutoUpdateNote::Updating) {
                return None;
            }
            Some(CargoNgItem {
                name: repo.name.clone(),
                full_name: repo.full_name.clone(),
                installed_hash: repo.cargo_installed_hash.clone(),
                remote_hash: repo.cargo_remote_hash.clone(),
                note,
            })
        })
        .collect()
}

impl App {
    fn collect_cargo_ng_items_for_view(&self) -> Vec<CargoNgItem> {
        collect_cargo_ng_items(
            &self.repos,
            &self.cargo_auto_update_notes,
            !self.cargo_ng_auto_opened,
        )
    }

    fn open_cargo_ng(&mut self, items: Vec<CargoNgItem>, auto_opened: bool) {
        self.show_cargo_ng = true;
        self.cargo_ng_auto_opened = auto_opened;
        self.cargo_ng_items = items;
        self.cargo_ng_selected = 0;
        self.cargo_ng_scroll = 0;
    }

    pub fn close_cargo_ng(&mut self) {
        self.show_cargo_ng = false;
    }

    /// 手動で開く。自動 update 中の repo も含める。
    pub fn open_cargo_ng_from_repos(&mut self) {
        let items = collect_cargo_ng_items(&self.repos, &self.cargo_auto_update_notes, true);
        self.open_cargo_ng(items, false);
    }

    /// 次の `try_auto_open_cargo_ng` で、人の手が要る NG があれば開くよう予約する。
    pub fn request_cargo_ng_auto_open(&mut self) {
        self.cargo_ng_auto_open_pending = true;
    }

    /// 予約があれば自動で開く。戻り値は実際に開いたかどうか。
    ///
    /// ユーザーが別の overlay を開いている間は予約を残し、閉じた後に開く。
    /// 未解決の報告を取りこぼさないため。
    pub fn try_auto_open_cargo_ng(&mut self) -> bool {
        if !self.cargo_ng_auto_open_pending || self.show_workflow_repo_exist || self.show_help {
            return false;
        }
        self.cargo_ng_auto_open_pending = false;
        if self.show_cargo_ng {
            self.refresh_cargo_ng();
            return false;
        }
        let items = collect_cargo_ng_items(&self.repos, &self.cargo_auto_update_notes, false);
        if items.is_empty() {
            return false;
        }
        self.open_cargo_ng(items, true);
        true
    }

    /// 開いている overlay の中身を repo の現状から作り直す。
    ///
    /// 自動で開いた overlay は、報告すべき NG が無くなったら閉じる。
    /// 手動で開いた overlay は、ユーザーが空の状態を確かめられるよう閉じない。
    pub fn refresh_cargo_ng(&mut self) {
        if !self.show_cargo_ng {
            return;
        }
        self.cargo_ng_items = self.collect_cargo_ng_items_for_view();
        if self.cargo_ng_auto_opened && self.cargo_ng_items.is_empty() {
            self.close_cargo_ng();
            return;
        }
        let max = self.cargo_ng_items.len().saturating_sub(1);
        self.cargo_ng_selected = self.cargo_ng_selected.min(max);
    }

    /// 新しい cargo check の周回に入る repo の note を消す。
    ///
    /// 自動 update 中の note は polling が続いている限り残す。
    pub fn clear_cargo_auto_update_notes_for_recheck(&mut self, repo_names: &[String]) {
        for name in repo_names {
            if self.cargo_auto_update_notes.get(name) != Some(&CargoAutoUpdateNote::Updating) {
                self.cargo_auto_update_notes.remove(name);
            }
        }
    }

    pub fn set_cargo_auto_update_note(&mut self, repo_name: &str, note: CargoAutoUpdateNote) {
        self.cargo_auto_update_notes
            .insert(repo_name.to_string(), note);
    }

    /// polling で installed==remote を確かめた repo の note を消し、overlay に反映する。
    pub fn resolve_cargo_auto_update(&mut self, repo_name: &str) {
        self.cargo_auto_update_notes.remove(repo_name);
        self.refresh_cargo_ng();
    }

    /// update しても解決しなかった repo を記録し、overlay で報告する。
    pub fn report_cargo_auto_update_unresolved(
        &mut self,
        repo_name: &str,
        note: CargoAutoUpdateNote,
    ) {
        self.set_cargo_auto_update_note(repo_name, note);
        self.request_cargo_ng_auto_open();
    }

    pub fn selected_cargo_ng(&self) -> Option<&CargoNgItem> {
        self.cargo_ng_items.get(self.cargo_ng_selected)
    }

    pub fn cargo_ng_move_down(&mut self, n: usize) {
        let max = self.cargo_ng_items.len().saturating_sub(1);
        self.cargo_ng_selected = (self.cargo_ng_selected + n).min(max);
    }

    pub fn cargo_ng_move_up(&mut self, n: usize) {
        self.cargo_ng_selected = self.cargo_ng_selected.saturating_sub(n);
    }

    pub fn adjust_cargo_ng_scroll(&mut self, visible: usize) {
        if visible == 0 {
            return;
        }
        if self.cargo_ng_selected < self.cargo_ng_scroll {
            self.cargo_ng_scroll = self.cargo_ng_selected;
        } else if self.cargo_ng_selected >= self.cargo_ng_scroll + visible {
            self.cargo_ng_scroll = self.cargo_ng_selected + 1 - visible;
        }
    }

    /// overlay で選んでいる repo へカーソルを移し、overlay を閉じる。
    ///
    /// 検索で絞り込み中などで対象が一覧に出ていない場合はカーソルを動かさない。
    pub fn jump_to_selected_cargo_ng(&mut self) {
        let Some(name) = self.selected_cargo_ng().map(|item| item.name.clone()) else {
            return;
        };
        if let Some(idx) = self.filtered_rows.iter().position(|row| match row {
            RepoRow::Repo(repo_idx) => self
                .repos
                .get(*repo_idx)
                .is_some_and(|repo| repo.name == name),
            RepoRow::Separator(_) => false,
        }) {
            self.row_cursor = idx;
            self.detail_selected = 0;
            self.detail_scroll = 0;
        }
        self.close_cargo_ng();
    }
}
