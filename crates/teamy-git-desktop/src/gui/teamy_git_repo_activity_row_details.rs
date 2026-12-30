use super::teamy_git_repo_activity_action::TeamyGitRepoActivityAction;
use super::teamy_git_repo_activity_row::TeamyGitRepoActivityRow;
use crate::operations::SessionListEntry;
use cloud_terrastodon_ui_shell::reflected_table_row_details::ReflectedTableRowDetails;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use teamy_git_review::operations::RepoActivityEntry;

/// Expandable row details for `Repos Activity` with Open Repo, Copy Path, and Reveal in Explorer.
#[derive(Debug)]
pub(super) struct TeamyGitRepoActivityRowDetails<'a> {
    entries: &'a [RepoActivityEntry],
    sessions: &'a [SessionListEntry],
    pub(super) actions: Vec<TeamyGitRepoActivityAction>,
}

impl<'a> TeamyGitRepoActivityRowDetails<'a> {
    pub(super) const fn new(
        entries: &'a [RepoActivityEntry],
        sessions: &'a [SessionListEntry],
    ) -> Self {
        Self {
            entries,
            sessions,
            actions: Vec::new(),
        }
    }

    fn find_entry(&self, path_text: &str) -> Option<&'a RepoActivityEntry> {
        self.entries
            .iter()
            .find(|entry| entry.path.display().to_string() == path_text)
    }

    fn matching_session(&self, path_text: &str) -> Option<&'a SessionListEntry> {
        self.sessions.iter().find(|session| {
            if cfg!(windows) {
                session.source.repo_path.eq_ignore_ascii_case(path_text)
            } else {
                session.source.repo_path == path_text
            }
        })
    }
}

impl<'a: 'row, 'row> ReflectedTableRowDetails<'row, ()> for TeamyGitRepoActivityRowDetails<'a> {
    fn height(&self, _row: ReflectedValue<'row>) -> f32 {
        126.0
    }

    fn inspectable_value(&self, row: ReflectedValue<'row>) -> Option<ReflectedValue<'row>> {
        let row_data = row.get::<TeamyGitRepoActivityRow>()?;
        self.find_entry(&row_data.path_text)
            .map(ReflectedValue::new)
            .or(Some(row))
    }

    fn show(&mut self, ui: &mut Ui, row: ReflectedValue<'row>, height: f32) -> Option<()> {
        let row_data = row.get::<TeamyGitRepoActivityRow>()?;
        let entry = self.find_entry(&row_data.path_text)?;
        let path_text = &row_data.path_text;
        let existing_session = self.matching_session(path_text);

        ScrollArea::vertical()
            .id_salt(("repo-activity-details", path_text))
            .max_height((height - 8.0).max(56.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Open Repo").clicked() {
                        self.actions
                            .push(TeamyGitRepoActivityAction::OpenRepo(entry.path.clone()));
                    }
                    if let Some(session) = existing_session
                        && ui.small_button("Resume latest review").clicked()
                    {
                        self.actions.push(TeamyGitRepoActivityAction::ResumeReview(
                            session.session_id.clone(),
                        ));
                    }
                    if ui.small_button("Copy Path").clicked() {
                        self.actions
                            .push(TeamyGitRepoActivityAction::CopyPaths(vec![
                                path_text.clone(),
                            ]));
                    }
                    if ui.small_button("Reveal in Explorer").clicked() {
                        self.actions
                            .push(TeamyGitRepoActivityAction::RevealInExplorer(
                                entry.path.clone(),
                            ));
                    }
                    ui.separator();
                    ui.weak(entry.checkout_kind.label());
                    if let Some(sha) = &entry.head_short_sha {
                        ui.separator();
                        ui.monospace(sha);
                    }
                });
                ui.monospace(path_text);
                if let Some(subject) = &entry.latest_commit_subject {
                    ui.label(subject);
                }
                let upstream = entry
                    .sync
                    .upstream_branch
                    .as_deref()
                    .unwrap_or("no upstream");
                ui.weak(format!(
                    "Upstream: {upstream} · Staged: {} · Unstaged: {} · Untracked: {}",
                    entry.dirty.staged_count,
                    entry.dirty.unstaged_count,
                    entry.dirty.untracked_count,
                ));
            });
        None
    }
}
