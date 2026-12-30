use super::teamy_git_changed_file_row_details::TeamyGitChangedFileRowDetails;
use super::teamy_git_folder_tree_row::TeamyGitFolderTreeRow;
use super::teamy_git_route::TeamyGitRoute;
use super::theme;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use crate::operations::ChangedFileReport;
use cloud_terrastodon_ui_shell::reflected_table_row_details::ReflectedTableRowDetails;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use eframe::egui::Button;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;

/// Expandable row details for the virtualized `Change tree` table, backing
/// `Summary | Rich | JSON` inspection against [`ChangedFileReport`] for files and
/// rolled-up [`TeamyGitFolderTreeRow`] summaries for folders.
#[derive(Debug)]
pub(super) struct TeamyGitFolderTreeRowDetails<'a> {
    session_id: SessionId,
    files: &'a [ChangedFileReport],
    dirty: bool,
    pub(super) status_updates: Vec<(RepoRelativePath, ReviewStatus)>,
}

impl<'a> TeamyGitFolderTreeRowDetails<'a> {
    #[must_use]
    pub(super) const fn new(
        session_id: SessionId,
        files: &'a [ChangedFileReport],
        dirty: bool,
    ) -> Self {
        Self {
            session_id,
            files,
            dirty,
            status_updates: Vec::new(),
        }
    }

    fn show_folder_summary(&mut self, ui: &mut Ui, entry: &TeamyGitFolderTreeRow, height: f32) {
        let palette = theme::palette(ui);
        ScrollArea::vertical()
            .id_salt(("folder-tree-row-details", entry.path.as_str()))
            .max_height((height - 8.0).max(52.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let pending_count = entry.file_count.saturating_sub(entry.reviewed_count);
                    if pending_count > 0
                        && ui
                            .add_enabled(
                                !self.dirty,
                                Button::new(format!("Mark folder reviewed ({pending_count})"))
                                    .small(),
                            )
                            .on_disabled_hover_text(
                                "Save or discard draft edits before updating review progress.",
                            )
                            .clicked()
                    {
                        for file in self.files {
                            if file.path.at_or_below(&entry.path)
                                && file.status != ReviewStatus::Reviewed
                            {
                                self.status_updates
                                    .push((file.path.clone(), ReviewStatus::Reviewed));
                            }
                        }
                    }
                    if entry.reviewed_count > 0
                        && ui
                            .add_enabled(
                                !self.dirty,
                                Button::new(format!(
                                    "Mark folder pending ({})",
                                    entry.reviewed_count
                                ))
                                .small(),
                            )
                            .on_disabled_hover_text(
                                "Save or discard draft edits before updating review progress.",
                            )
                            .clicked()
                    {
                        for file in self.files {
                            if file.path.at_or_below(&entry.path)
                                && file.status != ReviewStatus::Pending
                            {
                                self.status_updates
                                    .push((file.path.clone(), ReviewStatus::Pending));
                            }
                        }
                    }
                    if ui.small_button("Copy path").clicked() {
                        ui.ctx().copy_text(entry.path.as_str().to_owned());
                    }
                });
                ui.monospace(entry.path.as_str());
                ui.horizontal_wrapped(|ui| {
                    ui.weak(format!(
                        "{} · {}/{} reviewed",
                        entry.change, entry.reviewed_count, entry.file_count
                    ));
                    ui.weak("·");
                    ui.colored_label(palette.added_color(), format!("+{}", entry.added_lines));
                    ui.colored_label(palette.removed_color(), format!("−{}", entry.removed_lines));
                });
            });
    }
}

impl<'a: 'row, 'row> ReflectedTableRowDetails<'row, ShellTabOpen<TeamyGitRoute>>
    for TeamyGitFolderTreeRowDetails<'a>
{
    fn height(&self, row: ReflectedValue<'row>) -> f32 {
        if row
            .get::<TeamyGitFolderTreeRow>()
            .is_some_and(|entry| entry.is_folder)
        {
            88.0
        } else {
            112.0
        }
    }

    fn inspectable_value(&self, row: ReflectedValue<'row>) -> Option<ReflectedValue<'row>> {
        let entry = row.get::<TeamyGitFolderTreeRow>()?;
        if entry.is_folder {
            return Some(row);
        }
        self.files
            .iter()
            .find(|file| file.path == entry.path)
            .map(ReflectedValue::new)
            .or(Some(row))
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        row: ReflectedValue<'row>,
        height: f32,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let entry = row.get::<TeamyGitFolderTreeRow>()?;
        if entry.is_folder {
            self.show_folder_summary(ui, entry, height);
            return None;
        }
        let file = self
            .files
            .iter()
            .find(|candidate| candidate.path == entry.path)?;
        let mut file_details =
            TeamyGitChangedFileRowDetails::new(self.session_id.clone(), self.files, self.dirty);
        let navigation =
            file_details.show_file_summary(ui, file, &entry.change, &entry.detail, height);
        self.status_updates.extend(file_details.status_updates);
        navigation
    }
}
