use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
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
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;

/// Expandable row details for a changed file, backing `Summary | Rich | JSON` inspection
/// against the full [`ChangedFileReport`].
#[derive(Debug)]
pub(super) struct TeamyGitChangedFileRowDetails<'a> {
    session_id: SessionId,
    files: &'a [ChangedFileReport],
    dirty: bool,
    pub(super) status_updates: Vec<(RepoRelativePath, ReviewStatus)>,
}

impl<'a> TeamyGitChangedFileRowDetails<'a> {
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
}

impl<'a: 'row, 'row> ReflectedTableRowDetails<'row, ShellTabOpen<TeamyGitRoute>>
    for TeamyGitChangedFileRowDetails<'a>
{
    fn height(&self, _row: ReflectedValue<'row>) -> f32 {
        112.0
    }

    fn inspectable_value(&self, row: ReflectedValue<'row>) -> Option<ReflectedValue<'row>> {
        let entry_row = row.get::<TeamyGitChangedFileRow>()?;
        self.files
            .iter()
            .find(|file| file.path == entry_row.path)
            .map(ReflectedValue::new)
            .or(Some(row))
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        row: ReflectedValue<'row>,
        height: f32,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let entry_row = row.get::<TeamyGitChangedFileRow>()?;
        let file = self
            .files
            .iter()
            .find(|candidate| candidate.path == entry_row.path)?;
        self.show_file_summary(ui, file, &entry_row.change, &entry_row.detail, height)
    }
}

impl TeamyGitChangedFileRowDetails<'_> {
    pub(super) fn show_file_summary(
        &mut self,
        ui: &mut Ui,
        file: &ChangedFileReport,
        change: &str,
        detail: &str,
        height: f32,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let palette = theme::palette(ui);
        let mut navigation = None;
        ScrollArea::vertical()
            .id_salt(("changed-file-row-details", file.path.as_str()))
            .max_height((height - 8.0).max(52.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let open_link = ui.link("Open diff");
                    if let Some(open) = ShellTabOpen::from_navigation_response(&open_link, || {
                        TeamyGitRoute::review_file(self.session_id.clone(), file.path.clone())
                    }) {
                        navigation = Some(open);
                    }
                    ui.separator();
                    let next_status = file.status.toggled();
                    let label = match next_status {
                        ReviewStatus::Reviewed => "Mark reviewed",
                        ReviewStatus::Pending => "Mark pending",
                    };
                    if ui
                        .add_enabled(!self.dirty, Button::new(label).small())
                        .on_disabled_hover_text(
                            "Save or discard draft edits before updating review progress.",
                        )
                        .clicked()
                    {
                        self.status_updates.push((file.path.clone(), next_status));
                    }
                    ui.separator();
                    if ui.small_button("Copy path").clicked() {
                        ui.ctx().copy_text(file.path.as_str().to_owned());
                    }
                });
                ui.monospace(file.path.as_str());
                if let Some(previous) = &file.old_path {
                    ui.weak(format!("Renamed from {previous}"));
                }
                ui.horizontal_wrapped(|ui| {
                    let (marker, color) =
                        TeamyGitChangedFileRow::marker_for_label(change, &palette);
                    ui.label(RichText::new(format!("{marker} {change}")).color(color));
                    ui.weak("·");
                    ui.colored_label(palette.added_color(), format!("+{}", file.added_line_count));
                    ui.colored_label(
                        palette.removed_color(),
                        format!("−{}", file.deleted_line_count),
                    );
                    if !detail.is_empty() {
                        ui.weak("·");
                        ui.weak(detail);
                    }
                });
            });
        navigation
    }
}
