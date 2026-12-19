use super::AttachedReviewSession;
use super::SessionLauncherState;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::paths::AppHome;
use crate::store::SessionStore;
use eframe::egui::CentralPanel;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::Panel;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use eframe::egui::{self};
use std::sync::Arc;
use std::sync::OnceLock;
use tokio::runtime::Handle;

#[derive(Debug)]
pub struct ReviewGuiApp {
    pub(super) runtime: Handle,
    pub(super) app_home: AppHome,
    pub(super) store: SessionStore,
    pub(super) context: Arc<OnceLock<Context>>,
    pub(super) launcher: SessionLauncherState,
    pub(super) active: Option<AttachedReviewSession>,
    pub(super) show_launcher: bool,
    pub(super) notice: Option<String>,
}

impl eframe::App for ReviewGuiApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx();
        self.context.get_or_init(|| ctx.clone());
        if let Some(active) = &mut self.active {
            active.poll(ctx, !self.show_launcher, &mut self.notice);
            if !self.show_launcher {
                if active.show_reader(ui, &mut self.notice) {
                    self.launcher.refresh(&self.store);
                    self.show_launcher = true;
                }
                return;
            }
        }
        Panel::top("sessions").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Teamy Git · Sessions");
                if ui.button("Refresh").clicked() {
                    self.launcher.refresh(&self.store);
                }
                if self.active.is_some() && ui.button("Back to review").clicked() {
                    self.show_launcher = false;
                }
            });
        });
        CentralPanel::default()
            .frame(Frame::central_panel(ui.style()).inner_margin(Margin::symmetric(20, 14)))
            .show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    if let Some(message) = &self.notice {
                        ui.colored_label(ui.visuals().warn_fg_color, message);
                        if ui.button("Dismiss").clicked() {
                            self.notice = None;
                        }
                    }
                    self.saved_sessions(ui);
                    ui.add_space(16.);
                    self.open_form(ui);
                });
            });
    }
}

impl ReviewGuiApp {
    pub(super) const DIRTY_HINT: &str = "Save or discard draft edits before switching sessions";

    fn dirty(&self) -> bool {
        self.active.as_ref().is_some_and(|a| a.state.editor.dirty)
    }

    fn switch(&mut self, id: SessionId, view: ViewId) {
        if self.dirty() {
            self.notice = Some(Self::DIRTY_HINT.into());
            return;
        }
        match AttachedReviewSession::open(
            &self.runtime,
            self.app_home.clone(),
            self.store.clone(),
            id,
            view,
            Arc::clone(&self.context),
        ) {
            Ok(attached) => {
                // Replacing `active` drops the previous window marker and watcher cleanly.
                self.active = Some(attached);
                self.notice = None;
                self.show_launcher = false;
            }
            Err(error) => self.notice = Some(error.to_string()),
        }
    }

    fn saved_sessions(&mut self, ui: &mut Ui) {
        ui.heading("Saved sessions");
        if let Some(error) = &self.launcher.load_error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
        } else if self.launcher.sessions.is_empty() {
            ui.label("No saved review sessions yet. Open a pinned comparison below, or run teamy-git review open in a terminal.");
        }
        let mut chosen = None;
        for entry in &self.launcher.sessions {
            let current = self
                .active
                .as_ref()
                .is_some_and(|a| a.state.session.session_id == entry.session_id);
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if current {
                    ui.add_enabled(false, egui::Button::new("Current"));
                } else if ui
                    .add_enabled(!self.dirty(), egui::Button::new("Open"))
                    .on_disabled_hover_text(Self::DIRTY_HINT)
                    .clicked()
                {
                    chosen = Some(entry.session_id.clone());
                }
                ui.strong(entry.session_id.as_str());
                if let Some(pr) = entry.source.pr_number {
                    ui.label(format!("PR #{pr}"));
                }
                ui.monospace(format!(
                    "{}..{}",
                    entry.comparison.merge_base.short(),
                    entry.comparison.head.short()
                ));
                let count = entry.draft_count;
                ui.label(if count == 1 {
                    "1 draft".into()
                } else {
                    format!("{count} drafts")
                });
            });
            ui.weak(&entry.source.repo_path);
        }
        if let Some(id) = chosen {
            match SessionLauncherState::resolve_default_view(&self.store, &id) {
                Ok(view) => self.switch(id, view),
                Err(error) => self.notice = Some(error.to_string()),
            }
        }
    }

    fn open_form(&mut self, ui: &mut Ui) {
        ui.heading("Open pinned review");
        ui.add_space(8.);
        let form = &mut self.launcher;
        egui::Grid::new("pinned-review")
            .num_columns(2)
            .spacing([16., 8.])
            .show(ui, |ui| {
                for (label, value) in [
                    ("Repository path", &mut form.repo_path),
                    ("Base commit", &mut form.base),
                    ("Head commit", &mut form.head),
                    ("Merge base (optional)", &mut form.merge_base),
                    ("PR number (optional)", &mut form.pr_number),
                    ("Session ID (optional)", &mut form.session_id),
                ] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(value).desired_width(440.));
                    ui.end_row();
                }
            });
        ui.add_space(10.);
        if ui
            .add_enabled(!self.dirty(), egui::Button::new("Open review"))
            .on_disabled_hover_text(Self::DIRTY_HINT)
            .clicked()
            && let Ok((id, view)) = self.launcher.submit_open_review(&self.store)
        {
            self.switch(id, view);
        }
        if let Some(error) = &self.launcher.form_error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
        }
    }
}
