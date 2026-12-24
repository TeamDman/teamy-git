use super::PickerRow;
use super::PullPicker;
use super::theme;
use crate::domain::ChoiceAction as Action;
use crate::window_ipc::ChoiceRequest;
use eframe::egui::Align;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::Ui;
use eframe::egui::vec2;

impl PullPicker {
    pub fn show(&mut self, ui: &mut Ui) -> Option<ChoiceRequest> {
        let mut action = None;
        let compact = theme::compact(ui);
        let short = ui.available_width() < 570.;
        ui.horizontal(|ui| {
            if ui
                .button("←   Back")
                .on_hover_text("Back to GitHub   Esc")
                .clicked()
                || ui.is_enabled() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                action = Some(Action::Dismiss);
            }
            ui.label(theme::title(
                "Pull requests",
                if compact { 20. } else { 24. },
            ));
            ui.add(
                Label::new(
                    theme::secondary(self.repo.to_string())
                        .color(theme::palette(ui).accent_color()),
                )
                .truncate(),
            );
        });
        ui.add_space(if compact { 2. } else { 10. });
        let (changed, keys) = self.list.search(ui, "Filter by number, title or branch");
        if changed {
            self.filter();
        }
        action = keys.or(action);
        let count = self.list.indices.len();
        ui.horizontal(|ui| {
            ui.label(theme::secondary(format!(
                "{count} of {} open",
                self.items.len()
            )));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.list.query.is_empty() && ui.small_button("Clear filter").clicked() {
                    self.list.query.clear();
                    self.filter();
                    self.list.focus = true;
                }
            });
        });
        let available =
            ui.clip_rect().bottom() - ui.cursor().top() - if compact { 82. } else { 100. };
        if self.list.indices.is_empty() {
            self.empty(ui);
        } else if self.rows(ui, available) {
            action = Some(Action::Open);
        }
        ui.add_space(if compact { 2. } else { 8. });
        ui.horizontal(|ui| {
            if self.more && ui.button("Load more").clicked() {
                action = Some(Action::More);
            }
            if let Some(link) = self.current_link() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::primary(ui, &format!("Open PR #{}   →", link.number), true).clicked()
                        || ui.is_enabled()
                            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter))
                    {
                        action = Some(Action::Open);
                    }
                });
            }
        });
        if self.current_link().is_some() {
            ui.label(
                theme::secondary(if short {
                    "↑ ↓  Move     Enter  Open review     Esc  Back"
                } else {
                    "Click a result to open its review.     ↑ ↓  Move     Enter  Open     Esc  Back"
                })
                .size(13.),
            );
        }
        let action = action?;
        ui.is_enabled().then(|| ChoiceRequest {
            action,
            to: (action == Action::Open)
                .then(|| self.current_link().map(|p| p.number.to_string()))
                .flatten(),
            ..ChoiceRequest::default()
        })
    }

    fn rows(&mut self, ui: &mut Ui, available: f32) -> bool {
        let selected = self.list.rows(
            ui,
            ("github-pulls", self.repo.to_string()),
            if self.list.indices.len() == 1 {
                PickerRow::HEIGHT
            } else {
                available
            },
            PickerRow::HEIGHT,
            |ui, i, selected| {
                let pull = &self.items[i];
                let branch = format!("{}   →   {}", pull.head.label, pull.base.label);
                let kind = if pull.draft {
                    format!("#{}  Draft", pull.number)
                } else {
                    format!("#{}", pull.number)
                };
                PickerRow {
                    number: 0,
                    kind: &kind,
                    title: &pull.title,
                    detail: &branch,
                    location: "Open review  →",
                    tip: &format!(
                        "Open {} #{}\n{}\n{}",
                        self.repo, pull.number, pull.title, branch
                    ),
                }
                .show(ui, selected)
            },
        );

        selected.is_some()
    }

    fn empty(&self, ui: &mut Ui) {
        let (title, hint) = if self.items.is_empty() {
            (
                "No open pull requests",
                "Go back and paste a PR link to open a specific review.",
            )
        } else if self.more {
            (
                "No matches on the loaded pages",
                "Try another search or load more pull requests.",
            )
        } else {
            (
                "No matching pull requests",
                "Try another name, branch or PR number.",
            )
        };
        ui.allocate_ui(vec2(ui.available_width(), 72.), |ui| {
            ui.add_space(8.);
            ui.label(theme::title(title, 16.));
            ui.label(theme::secondary(hint));
        });
    }
}
