use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
use super::teamy_git_diff_stat::TeamyGitDiffStat;
use super::teamy_git_folder_node::TeamyGitFolderNode;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use eframe::egui::Id;
use facet::Facet;

/// Flattened, Facet-reflected row representing either a compressed directory or a changed
/// file in the virtualized `Change tree` table.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub(super) struct TeamyGitFolderTreeRow {
    pub id: String,
    pub parent_id: Option<String>,
    pub is_folder: bool,
    pub session_id: String,
    pub label: String,
    pub path: RepoRelativePath,
    pub change: String,
    pub review_state: String,
    pub added_lines: usize,
    pub removed_lines: usize,
    pub diff_stat: TeamyGitDiffStat,
    pub detail: String,
    pub file_count: usize,
    pub reviewed_count: usize,
}

impl TeamyGitFolderTreeRow {
    #[must_use]
    pub(super) fn from_folder(
        session_id: &SessionId,
        parent_id: Option<&str>,
        folder: &TeamyGitFolderNode,
        path: RepoRelativePath,
    ) -> Self {
        let change = if folder.file_count == 1 {
            "1 file".to_owned()
        } else {
            format!("{} files", folder.file_count)
        };
        let review_state = if folder.file_count > 0 && folder.reviewed_count == folder.file_count {
            "Reviewed".to_owned()
        } else if folder.reviewed_count > 0 {
            format!("{}/{} reviewed", folder.reviewed_count, folder.file_count)
        } else {
            "Pending".to_owned()
        };
        Self {
            id: folder.full_path.clone(),
            parent_id: parent_id.map(str::to_owned),
            is_folder: true,
            session_id: session_id.as_str().to_owned(),
            label: folder.label.clone(),
            path,
            change,
            review_state,
            added_lines: folder.added_lines,
            removed_lines: folder.removed_lines,
            diff_stat: TeamyGitDiffStat::new(folder.added_lines, folder.removed_lines),
            detail: String::new(),
            file_count: folder.file_count,
            reviewed_count: folder.reviewed_count,
        }
    }

    #[must_use]
    pub(super) fn from_file(parent_id: Option<&str>, row: &TeamyGitChangedFileRow) -> Self {
        let reviewed = usize::from(row.is_reviewed());
        Self {
            id: format!("file:{}", row.path.as_str()),
            parent_id: parent_id.map(str::to_owned),
            is_folder: false,
            session_id: row.session_id.clone(),
            label: row.file.clone(),
            path: row.path.clone(),
            change: row.change.clone(),
            review_state: row.review_state.clone(),
            added_lines: row.added_lines,
            removed_lines: row.removed_lines,
            diff_stat: row.diff_stat,
            detail: row.detail.clone(),
            file_count: 1,
            reviewed_count: reviewed,
        }
    }

    #[must_use]
    pub(super) fn row_id(&self) -> Id {
        if self.is_folder {
            Id::new(("teamy-git-folder", self.path.as_str()))
        } else {
            TeamyGitChangedFileRow::row_id(self.path.as_str())
        }
    }

    #[must_use]
    pub(super) const fn is_reviewed(&self) -> bool {
        self.file_count > 0 && self.reviewed_count == self.file_count
    }
}
