use super::ReviewLabel;
use super::SessionLauncherState;
use super::theme;
use crate::domain::CompareFilter;
use crate::domain::SessionId;
use crate::operations::SessionListEntry;
use crate::store::SessionStore;
use crate::window_ipc::CompareAction;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::TextWrapMode;
use eframe::egui::Ui;
use std::collections::BTreeSet;
use std::mem;

#[derive(Debug)]
pub(super) struct ReviewChoices {
    choices: Vec<SessionListEntry>,
    titles: Vec<ReviewLabel>,
    pub sessions: Vec<SessionId>,
    pub query: String,
    pub matching: Vec<usize>,
    focus: bool,
}

impl ReviewChoices {
    pub fn load(
        store: &SessionStore,
        sessions: Vec<SessionId>,
        query: String,
    ) -> eyre::Result<Self> {
        let form = SessionLauncherState::load(store);
        if let Some(error) = form.load_error {
            eyre::bail!(error);
        }
        let choices = form.sessions;
        eyre::ensure!(
            sessions.iter().collect::<BTreeSet<_>>().len() == sessions.len(),
            "Select each review once."
        );
        for session in &sessions {
            eyre::ensure!(
                choices.iter().any(|c| c.session_id == *session),
                "Unknown saved session {session}"
            );
        }
        let titles = choices
            .iter()
            .map(|entry| ReviewLabel::new(&entry.session_id, &entry.source))
            .collect();
        let mut form = Self {
            sessions,
            choices,
            query,
            titles,
            matching: Vec::new(),
            focus: true,
        };
        form.refresh();
        Ok(form)
    }

    fn refresh(&mut self) {
        let query = self.query.to_lowercase();
        self.matching = self
            .choices
            .iter()
            .enumerate()
            .filter_map(|(i, entry)| {
                self.titles[i]
                    .matches(&query, &entry.session_id, &entry.source)
                    .then_some(i)
            })
            .collect();
    }

    fn list(&mut self, ui: &mut Ui, height: f32) {
        if self.matching.is_empty() {
            let hint = if self.choices.is_empty() {
                "Open reviews from the launcher to see them here."
            } else {
                "No matching reviews."
            };
            ui.label(theme::secondary(hint));
        } else {
            let rows = (height - 174.).max(70.);
            ScrollArea::vertical()
                .id_salt("saved-reviews")
                .auto_shrink([false, false])
                .min_scrolled_height(rows)
                .max_height(rows)
                .show_rows(ui, 32., self.matching.len(), |ui, visible| {
                    for index in visible {
                        let i = self.matching[index];
                        let entry = &self.choices[i];
                        let id = &entry.session_id;
                        let mut check = self.sessions.contains(id);
                        ui.horizontal(|ui| {
                            ui.set_height(32.);
                            let width = ui.available_width() * 0.48;
                            ui.scope(|ui| {
                                ui.set_width(width);
                                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                                if ui
                                    .checkbox(&mut check, &self.titles[i].title)
                                    .on_hover_text(id.as_str())
                                    .changed()
                                {
                                    if check {
                                        self.sessions.push(id.clone());
                                    } else {
                                        self.sessions.retain(|other| other != id);
                                    }
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let change = format!(
                                    "{:.7} → {:.7}",
                                    entry.comparison.merge_base.as_str(),
                                    entry.comparison.head.as_str()
                                );
                                ui.label(theme::secondary(change).size(13.).monospace());
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.add(
                                        Label::new(theme::secondary(&self.titles[i].detail))
                                            .truncate(),
                                    )
                                    .on_hover_text(id.to_string());
                                });
                            });
                        });
                    }
                });
        }
    }

    pub fn show(&mut self, ui: &mut Ui, height: f32) -> Option<CompareAction> {
        ui.horizontal(|ui| {
            ui.label(theme::title("Compare reviews", 21.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new("Close   Esc").frame_when_inactive(false))
                    .clicked()
                {
                    ui.close();
                }
            });
        });
        ui.label(theme::secondary(
            "Choose two or more saved reviews to group identical changes and find differences.",
        ));
        ui.horizontal(|ui| {
            let field = ui.add(
                TextEdit::singleline(&mut self.query)
                    .margin(8)
                    .char_limit(256)
                    .hint_text("Filter by project or session")
                    .desired_width(ui.available_width() - 246.),
            );
            if mem::take(&mut self.focus) {
                field.request_focus();
            }
            if field.changed() {
                self.refresh();
            }
            if ui
                .add_enabled(
                    !self.matching.is_empty(),
                    Button::new(format!("Select all ({})", self.matching.len())),
                )
                .clicked()
            {
                let mut selected: BTreeSet<_> = self.sessions.iter().cloned().collect();
                for &i in &self.matching {
                    let id = &self.choices[i].session_id;
                    if selected.insert(id.clone()) {
                        self.sessions.push(id.clone());
                    }
                }
            }
            if ui
                .add_enabled(!self.sessions.is_empty(), Button::new("Clear"))
                .clicked()
            {
                self.sessions.clear();
            }
        });
        ui.separator();
        self.list(ui, height);
        ui.separator();
        let ready = self.sessions.len() >= 2;
        let pressed = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        let clicked = ui
            .horizontal(|ui| {
                ui.label(
                    theme::title(format!("{} selected", self.sessions.len()), 15.)
                        .color(theme::palette(ui).accent_color()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let clicked = theme::primary(ui, "Compare changes", ready).clicked();
                    ui.label(theme::secondary("Ctrl+Enter"));
                    clicked
                })
                .inner
            })
            .inner;
        (ready && (pressed || clicked)).then(|| CompareAction::Run {
            sessions: self.sessions.clone(),
            filter: CompareFilter::default(),
            path: None,
        })
    }
}
