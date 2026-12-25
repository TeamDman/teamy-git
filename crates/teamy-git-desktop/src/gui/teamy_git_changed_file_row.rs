use super::ChangedFiles;
use super::jar_filter;
use super::teamy_git_diff_stat::TeamyGitDiffStat;
use crate::domain::FileChangeKind;
use crate::domain::GitFileMode;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use crate::operations::ChangedFileReport;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use eframe::egui::Color32;
use eframe::egui::Id;
use facet::Facet;

/// Flattened, Facet-reflected table row for a review's `Changed files` view.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub(super) struct TeamyGitChangedFileRow {
    pub session_id: String,
    pub change: String,
    pub file: String,
    pub review_state: String,
    pub added_lines: usize,
    pub removed_lines: usize,
    pub diff_stat: TeamyGitDiffStat,
    pub folder: String,
    pub detail: String,
    pub path: RepoRelativePath,
}

impl TeamyGitChangedFileRow {
    #[must_use]
    pub(super) fn from_report(session_id: &SessionId, file: &ChangedFileReport) -> Self {
        let change = Self::change_label(file.change_kind).to_owned();
        let review_state = Self::review_state_label(file.status).to_owned();
        let folder = file
            .path
            .as_str()
            .rsplit_once('/')
            .map_or("Root", |(dir, _)| dir)
            .to_owned();
        let detail = Self::detail_label(file);
        Self {
            session_id: session_id.as_str().to_owned(),
            change,
            file: file.path.file_name().to_owned(),
            review_state,
            added_lines: file.added_line_count,
            removed_lines: file.deleted_line_count,
            diff_stat: TeamyGitDiffStat::new(file.added_line_count, file.deleted_line_count),
            folder,
            detail,
            path: file.path.clone(),
        }
    }

    #[must_use]
    pub(super) const fn change_label(kind: FileChangeKind) -> &'static str {
        match kind {
            FileChangeKind::Added => "Added",
            FileChangeKind::Modified => "Modified",
            FileChangeKind::Renamed => "Renamed",
            FileChangeKind::Deleted => "Deleted",
        }
    }

    #[must_use]
    pub(super) const fn review_state_label(status: ReviewStatus) -> &'static str {
        match status {
            ReviewStatus::Pending => "Pending",
            ReviewStatus::Reviewed => "Reviewed",
        }
    }

    #[must_use]
    pub(super) fn row_id(path: &str) -> Id {
        Id::new(("teamy-git-changed-file", path))
    }

    #[must_use]
    pub(super) fn change_kind(&self) -> FileChangeKind {
        match self.change.as_str() {
            "Added" => FileChangeKind::Added,
            "Renamed" => FileChangeKind::Renamed,
            "Deleted" => FileChangeKind::Deleted,
            _ => FileChangeKind::Modified,
        }
    }

    #[must_use]
    pub(super) fn is_reviewed(&self) -> bool {
        self.review_state == "Reviewed"
    }

    #[must_use]
    pub(super) fn marker_for_label(
        change: &str,
        palette: &ShellThemePalette,
    ) -> (&'static str, Color32) {
        let kind = match change {
            "Added" => FileChangeKind::Added,
            "Renamed" => FileChangeKind::Renamed,
            "Deleted" => FileChangeKind::Deleted,
            _ => FileChangeKind::Modified,
        };
        ChangedFiles::marker(kind, palette)
    }

    fn detail_label(file: &ChangedFileReport) -> String {
        if let Some(jar) = &file.jar {
            return jar_filter::label(jar).to_owned();
        }
        if file.rust_formatting {
            return "Rust format".to_owned();
        }
        if file.java_spacing.is_some() {
            return "Java spacing".to_owned();
        }
        if let Some(detail) = file.text_equivalence {
            return match (
                detail.banner_side,
                detail.line_endings || detail.final_newline,
            ) {
                (Some(_), true) => "Banner + EOL",
                (Some(_), false) => "Banner only",
                (None, _) => "EOL only",
            }
            .to_owned();
        }
        if let Some(previous) = &file.old_path {
            return format!("From {previous}");
        }
        if file.added_line_count == 0 && file.deleted_line_count == 0 {
            match file.head_mode.or(file.base_mode) {
                Some(GitFileMode::Submodule) => return "Submodule".to_owned(),
                Some(GitFileMode::Symlink) => return "Symlink".to_owned(),
                Some(GitFileMode::Executable) if file.base_mode != file.head_mode => {
                    return "Executable".to_owned();
                }
                Some(GitFileMode::Regular) if file.base_mode == Some(GitFileMode::Executable) => {
                    return "Regular".to_owned();
                }
                _ => {}
            }
        }
        String::new()
    }
}
