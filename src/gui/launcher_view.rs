use super::CommandPalette;
use super::LauncherAction as Action;
use super::LauncherScreen;
use super::ReviewIcon;
use super::theme;
use crate::domain::ReviewSource;
use crate::operations::SessionListEntry;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::CentralPanel;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::Panel;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Sense;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::WidgetInfo;
use eframe::egui::WidgetType;
use std::path::Path;

impl LauncherScreen {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        previous: bool,
    ) -> Option<Action> {
        let mut action = None;
        let compact = theme::compact(ui);
        let rail = (ui.available_width() * 0.25).clamp(212., 312.);
        Panel::left("recent-reviews")
            .exact_size(rail)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::RAIL)
                    .inner_margin(Margin::symmetric(
                        if compact { 12 } else { 18 },
                        if compact { 12 } else { 24 },
                    )),
            )
            .show(ui, |ui| self.rail(ui, previous, &mut action));
        CentralPanel::default()
            .frame(Frame::new().fill(theme::CANVAS))
            .show(ui, |ui| {
                let inset = ((ui.available_width() - 710.) / 2.).max(24.);
                let height = ui.available_height();
                let top = if compact {
                    12.
                } else if self.picker.is_some() {
                    22.
                } else {
                    ((height - 495.) * 0.42).clamp(20., 138.)
                };
                ScrollArea::vertical()
                    .id_salt((
                        "review-setup",
                        self.picker.as_ref().map(|(target, _)| *target),
                    ))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(top);
                        ui.horizontal_top(|ui| {
                            ui.add_space(inset);
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - inset).max(100.));
                                if let Some(message) = notice.as_deref() {
                                    let dismissed = ui
                                        .horizontal_wrapped(|ui| {
                                            let dismiss = ui.button("Dismiss").clicked();
                                            ui.colored_label(theme::WARNING, message);
                                            dismiss
                                        })
                                        .inner;
                                    if dismissed {
                                        *notice = None;
                                    }
                                    ui.add_space(if compact { 4. } else { 12. });
                                }
                                if self.picker.is_some() {
                                    self.choices(ui, &mut action);
                                } else {
                                    self.form.setup(ui, &mut action);
                                }
                                ui.add_space(22.);
                            });
                        });
                    });
            });
        action
    }

    fn rail(&mut self, ui: &mut Ui, previous: bool, action: &mut Option<Action>) {
        let compact = theme::compact(ui);
        if compact {
            ui.spacing_mut().item_spacing.y = 4.;
        }
        ui.horizontal(|ui| {
            ReviewIcon::brand(ui);
            ui.add_space(3.);
            ui.label(theme::title("Teamy Git", 22.));
        });
        ui.add_space(if compact { 8. } else { 18. });
        if previous {
            if ui
                .add_sized([ui.available_width(), 36.], Button::new("Back to review"))
                .clicked()
            {
                *action = Some(Action::Back);
            }
            ui.add_space(12.);
        }
        self.workspace_rail(ui, action);
        let refresh =
            ui.is_enabled() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::R));
        ui.horizontal(|ui| {
            ui.label(theme::title("Recent reviews", 15.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new(theme::secondary("Refresh")).frame_when_inactive(false))
                    .on_hover_text("Refresh saved sessions   Ctrl+R")
                    .clicked()
                    || refresh
                {
                    *action = Some(Action::Refresh);
                }
            });
        });
        ui.add_space(5.);
        if self.form.sessions.len() >= 2
            && self.picker.is_none()
            && ui
                .add_sized(
                    [ui.available_width(), 30.],
                    Button::new("Compare reviews    F6"),
                )
                .clicked()
        {
            *action = Some(Action::Compare);
        }
        let height = (ui.available_height() - 44.).max(48.);
        ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, false])
            .id_salt("sessions")
            .show(ui, |ui| {
                if let Some(error) = &self.form.load_error {
                    ui.colored_label(theme::WARNING, error);
                } else if self.form.sessions.is_empty() {
                    ui.add_space(if height < 135. { 0. } else { 32. });
                    ui.vertical_centered(|ui| {
                        if height > 105. {
                            ReviewIcon::History.inline(ui, 28., theme::OUTLINE);
                            ui.add_space(5.);
                        }
                        ui.label(theme::secondary("No reviews yet"));
                        if height > 80. {
                            ui.label(theme::secondary("Open a comparison to save it here."));
                        }
                    });
                } else {
                    if self.form.sessions.len() > 1 || !self.search.is_empty() {
                        ui.add(
                            TextEdit::singleline(&mut self.search)
                                .desired_width(f32::INFINITY)
                                .margin(7)
                                .hint_text("Find a review"),
                        );
                        ui.add_space(4.);
                    }
                    let query = self.search.to_lowercase();
                    let mut any = false;
                    for entry in &self.form.sessions {
                        let title = Self::source_title(&entry.source);
                        let id = entry.session_id.as_str();
                        if !query.is_empty()
                            && !title.to_lowercase().contains(&query)
                            && !id.to_lowercase().contains(&query)
                        {
                            continue;
                        }
                        any = true;
                        if Self::session_row(ui, entry, &title) {
                            *action = Some(Action::Resume(entry.session_id.clone()));
                        }
                    }
                    if !any {
                        ui.label(theme::secondary("No matching reviews"));
                    }
                }
            });
        self.footer(ui, action);
    }

    fn footer(&self, ui: &mut Ui, action: &mut Option<Action>) {
        ui.separator();
        ui.horizontal(|ui| {
            ReviewIcon::Lock.inline(ui, 16., theme::MUTED);
            let narrow = ui.available_width() < 218.;
            ui.label(
                theme::secondary(if narrow {
                    "Local drafts"
                } else {
                    "Drafts stay local"
                })
                .size(13.),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.picker.is_none() && CommandPalette::button(ui, narrow) {
                    *action = Some(Action::Commands);
                }
            });
        });
    }

    pub(super) fn source_title(source: &ReviewSource) -> String {
        if let Some(pair) = &source.folders {
            let path = Path::new(&pair.head);
            let source = path
                .components()
                .rev()
                .take(3)
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            return source.into_iter().rev().collect::<Vec<_>>().join("/");
        }
        let repo = source.repository_name();
        match source.pr_number {
            Some(n) => format!("{repo}   #{n}"),
            None => repo,
        }
    }

    fn session_row(ui: &mut Ui, entry: &SessionListEntry, title: &str) -> bool {
        let id = entry.session_id.as_str();
        let row = Frame::new().inner_margin(8).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.;
            ui.add(Label::new(theme::title(title, 15.)).truncate());
            ui.add(Label::new(theme::secondary(id)).truncate());
            let drafts = match entry.draft_count {
                0 => String::new(),
                1 => "   ·   1 draft".into(),
                n => format!("   ·   {n} drafts"),
            };
            let summary = if entry.reviewed_count > 0 {
                format!("{} reviewed{drafts}", entry.reviewed_count)
            } else {
                format!(
                    "{:.7}  →  {:.7}{drafts}",
                    entry.comparison.merge_base.as_str(),
                    entry.comparison.head.as_str()
                )
            };
            ui.add(
                Label::new(
                    RichText::new(summary)
                        .monospace()
                        .size(12.)
                        .color(theme::MUTED),
                )
                .truncate(),
            );
        });
        let response = ui.interact(row.response.rect, ui.make_persistent_id(id), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Button,
                ui.is_enabled(),
                format!("Open {title} {id}"),
            )
        });
        if response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(response.rect, 6., theme::ACCENT.gamma_multiply(0.09));
        }
        let source = entry.source.folders.as_ref().map_or_else(
            || entry.source.repo_path.clone(),
            |p| format!("{}\n{}", p.base, p.head),
        );
        response
            .on_hover_text(format!("{id}\n{source}\n{}", entry.updated_at))
            .clicked()
    }
}
