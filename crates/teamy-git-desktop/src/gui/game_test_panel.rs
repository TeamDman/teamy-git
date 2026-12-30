use super::AttachedReviewSession;
use super::ReviewWindowState;
use super::theme;
use eframe::egui::Button;
use eframe::egui::ComboBox;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::TryRecvError;
use std::thread;
use teamy_git_review::test_run::ReviewedRevision;
use teamy_git_review::test_run::ReviewedTestFile;
use teamy_git_review::test_run::SfmProvider;
use teamy_git_review::test_run::TestPlan;
use teamy_git_review::test_run::TestRun;

#[derive(Debug)]
pub(super) struct GameTestPanel {
    revision: ReviewedRevision,
    rx: Receiver<Result<TestPlan, String>>,
    result: Option<Result<TestPlan, String>>,
}

impl ReviewWindowState {
    pub(super) fn game_test_revision(&self) -> Option<ReviewedRevision> {
        self.session.source.folders.as_ref()?;
        let file = self.current_file()?;
        if !SfmProvider::accepts(&file.path) {
            return None;
        }
        Some(ReviewedRevision {
            session: self.session.session_id.clone(),
            head: self.session.comparison.head.clone(),
            path: file.path.clone(),
            blob: file.head_blob_id.clone()?,
        })
    }
}

impl AttachedReviewSession {
    pub(super) fn show_game_tests(&mut self, notice: &mut Option<String>) {
        let Some(revision) = self.state.game_test_revision() else {
            *notice = Some("Open an updated GameTest source file in an SFM folder review".into());
            return;
        };
        let (tx, rx) = mpsc::channel();
        let store = self.state.store.clone();
        let ctx = self.ctx.clone();
        let pin = revision.clone();
        let task = thread::Builder::new()
            .name("teamy-git-test-catalog".into())
            .spawn(move || {
                let plan = ReviewedTestFile::load(&store, &pin.session, &pin.path, Some(&pin))
                    .and_then(|file| TestRun::plan(&SfmProvider, &file, None))
                    .map_err(|e| format!("{e:#}"));
                let _ = tx.send(plan);
                ctx.request_repaint();
            });
        if let Err(error) = task {
            *notice = Some(format!("Cannot inspect tests. {error}"));
            return;
        }
        self.game_tests = Some(GameTestPanel {
            revision,
            rx,
            result: None,
        });
    }

    pub(super) fn test_dialog(&mut self, notice: &mut Option<String>) {
        let Some(panel) = &mut self.game_tests else {
            return;
        };
        if panel.result.is_none() {
            panel.result = match panel.rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Test discovery stopped before returning a plan".into()))
                }
            };
        }
        let unchanged = self.state.game_test_revision().as_ref() == Some(&panel.revision);
        let mut close = false;
        let mut refresh = false;
        let modal = theme::picker_modal(&self.ctx, "game-test-plan").show(&self.ctx, |ui| {
            ui.set_max_width((self.ctx.viewport_rect().width() - 60.).clamp(240., 720.));
            ui.heading("GameTests");
            ui.label(panel.revision.path.file_name());
            ui.monospace(format!(
                "Updated · {} · blob {}",
                panel.revision.head,
                panel.revision.blob.short()
            ));
            if unchanged {
                match &mut panel.result {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Checking the reviewed source and SFM test catalog…");
                        });
                    }
                    Some(Err(error)) => {
                        ui.colored_label(ui.visuals().error_fg_color, error.as_str());
                    }
                    Some(Ok(plan)) => {
                        ScrollArea::vertical()
                            .max_height(self.ctx.viewport_rect().height() * 0.5)
                            .show(ui, |ui| show_plan(ui, plan));
                    }
                }
            } else {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Review selection changed. Recheck this file.",
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(panel.result.is_some(), Button::new("Recheck"))
                    .clicked()
                {
                    refresh = true;
                }
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        });
        if close || modal.should_close() {
            self.game_tests = None;
        } else if refresh {
            self.show_game_tests(notice);
        }
    }
}

fn show_plan(ui: &mut Ui, plan: &mut TestPlan) {
    let discovery = &plan.discovery;
    ui.monospace(&discovery.projection);
    if discovery.reviewed_sha256 == discovery.working_sha256 {
        ui.label("Reviewed file matches the projection on disk");
    } else {
        ui.colored_label(
            ui.visuals().error_fg_color,
            "Stale review · working source differs",
        );
    }
    ui.collapsing("Source evidence", |ui| {
        ui.label(&discovery.project_root);
        ui.monospace(format!("Reviewed SHA-256  {}", discovery.reviewed_sha256));
        ui.monospace(format!("Working SHA-256  {}", discovery.working_sha256));
        ui.monospace(format!("Toolchain SHA-256  {}", discovery.toolchain_sha256));
        for entry in &discovery.catalog_entries {
            ui.monospace(entry);
        }
        for log in &discovery.logs {
            ui.monospace(log);
        }
    });
    if !discovery.tests.is_empty() {
        ui.label(format!("{} test candidates", discovery.tests.len()));
        ComboBox::from_id_salt("test-case")
            .selected_text(plan.selected.as_deref().unwrap_or("Choose a test"))
            .width(ui.available_width().min(620.))
            .show_ui(ui, |ui| {
                for test in &discovery.tests {
                    ui.selectable_value(&mut plan.selected, Some(test.id.clone()), &test.id);
                }
            });
        if let Some(id) = &plan.selected {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy test ID").clicked() {
                    ui.ctx().copy_text(id.clone());
                }
                if let Some(test) = discovery.tests.iter().find(|t| &t.id == id) {
                    ui.weak(&test.evidence);
                }
            });
        }
    }
    // No native SFM operation currently guarantees an attested, isolated runtime.
    ui.add_enabled(false, Button::new("Run GameTest"))
        .on_disabled_hover_text(&plan.next_step);
    ui.label(&plan.next_step);
    ui.weak("No test was launched. No current result or execution receipt.");
}
