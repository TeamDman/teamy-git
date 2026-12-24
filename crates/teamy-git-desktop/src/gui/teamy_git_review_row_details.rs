use super::LauncherAction;
use super::ReviewLabel;
use super::teamy_git_review_row::TeamyGitReviewRow;
use super::teamy_git_route::TeamyGitRoute;
use crate::operations::SessionListEntry;
use cloud_terrastodon_ui_shell::reflected_table_row_details::ReflectedTableRowDetails;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use cloud_terrastodon_ui_shell::shell_tab_open::ShellTabOpen;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;

/// Expandable row details showing comparison metadata, source paths, and archive toggle.
#[derive(Debug)]
pub(super) struct TeamyGitReviewRowDetails<'a> {
    sessions: &'a [SessionListEntry],
    pub(super) actions: Vec<LauncherAction>,
}

impl<'a> TeamyGitReviewRowDetails<'a> {
    pub(super) const fn new(sessions: &'a [SessionListEntry]) -> Self {
        Self {
            sessions,
            actions: Vec::new(),
        }
    }
}

impl<'a: 'row, 'row> ReflectedTableRowDetails<'row, ShellTabOpen<TeamyGitRoute>>
    for TeamyGitReviewRowDetails<'a>
{
    fn height(&self, _row: ReflectedValue<'row>) -> f32 {
        118.0
    }

    fn inspectable_value(&self, row: ReflectedValue<'row>) -> Option<ReflectedValue<'row>> {
        let entry_row = row.get::<TeamyGitReviewRow>()?;
        self.sessions
            .iter()
            .find(|session| session.session_id.as_str() == entry_row.session_id)
            .map(ReflectedValue::new)
            .or(Some(row))
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        row: ReflectedValue<'row>,
        height: f32,
    ) -> Option<ShellTabOpen<TeamyGitRoute>> {
        let entry_row = row.get::<TeamyGitReviewRow>()?;
        let entry = self
            .sessions
            .iter()
            .find(|session| session.session_id.as_str() == entry_row.session_id)?;
        let mut navigation = None;
        ScrollArea::vertical()
            .id_salt(("review-row-details", entry.session_id.as_str()))
            .max_height((height - 8.0).max(52.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let link = ui.link("Open review");
                    if let Some(open) = ShellTabOpen::from_navigation_response(&link, || {
                        TeamyGitRoute::review(entry.session_id.clone())
                    }) {
                        navigation = Some(open);
                    }
                    ui.separator();
                    let label = if entry_row.archived {
                        "Restore review"
                    } else {
                        "Archive review"
                    };
                    if ui.small_button(label).clicked() {
                        self.actions.push(LauncherAction::Archive(
                            entry.session_id.clone(),
                            !entry_row.archived,
                        ));
                    }
                    ui.separator();
                    ui.monospace(entry.session_id.as_str());
                });
                let source_text = if let Some(jars) = &entry.source.jars {
                    ReviewLabel::jar_tip(jars)
                } else if let Some(folders) = &entry.source.folders {
                    ReviewLabel::folder_tip(folders)
                } else {
                    entry.source.repo_path.clone()
                };
                ui.weak(source_text);
                ui.monospace(format!(
                    "{} → {} · {} reviewed · {} drafts · updated {}",
                    entry.comparison.merge_base.as_str(),
                    entry.comparison.head.as_str(),
                    entry.reviewed_count,
                    entry.draft_count,
                    entry.updated_at,
                ));
            });
        navigation
    }
}
