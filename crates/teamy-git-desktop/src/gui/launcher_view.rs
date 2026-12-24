use super::CommandPalette;
use super::LauncherAction as Action;
use super::LauncherScreen;
use super::ReviewIcon;
use super::ReviewLabel;
use super::SessionLauncherState;
use super::launcher_folders::RecentFolderDrag;
use super::theme;
use crate::domain::LauncherMode;
use crate::operations::SessionListEntry;
use crate::operations::WorkspaceOperation;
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
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Retained for launcher_input tests while live UI renders via PortalShell"
        )
    )]
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        previous: bool,
    ) -> Option<Action> {
        let palette = theme::palette(ui);
        let mut action = None;
        let compact = theme::compact(ui);
        let rail = (ui.available_width() * 0.25).clamp(212., 312.);
        Panel::left("recent-reviews")
            .exact_size(rail)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(palette.sidebar_color())
                    .inner_margin(Margin::symmetric(
                        if compact { 12 } else { 18 },
                        if compact { 12 } else { 24 },
                    )),
            )
            .show(ui, |ui| self.rail(ui, previous, &mut action));
        CentralPanel::default()
            .frame(Frame::new().fill(palette.canvas_color()))
            .show(ui, |ui| {
                let inset = ((ui.available_width() - 710.) / 2.).max(24.);
                let height = ui.available_height();
                let top =
                    if compact || (self.picker.is_none() && SessionLauncherState::short_form(ui)) {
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
                                            ui.colored_label(palette.warning_color(), message);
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

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Retained for launcher_input tests while live UI renders via PortalShell"
        )
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "Legacy standalone launcher rail kept intact for launcher_input tests"
    )]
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
        if self.form.mode == LauncherMode::Folders && self.picker.is_none() {
            self.recent_folders(ui);
        }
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
        ui.checkbox(&mut self.show_archived, "Show archived");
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
        let palette = theme::palette(ui);
        let height = (ui.available_height() - 44.).max(48.);
        ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, false])
            .id_salt("sessions")
            .show(ui, |ui| {
                if let Some(error) = &self.form.load_error {
                    ui.colored_label(palette.warning_color(), error);
                } else if self.form.sessions.is_empty() {
                    ui.add_space(if height < 135. { 0. } else { 32. });
                    ui.vertical_centered(|ui| {
                        if height > 105. {
                            ReviewIcon::History.inline(ui, 28., palette.outline_color());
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
                    let query = &self.search;
                    let mut any = false;
                    for entry in &self.form.sessions {
                        let archived = self
                            .form
                            .workspace
                            .archived_reviews
                            .iter()
                            .any(|id| id == entry.session_id.as_str());
                        if archived && !self.show_archived {
                            continue;
                        }
                        let label = ReviewLabel::new(&entry.session_id, &entry.source);
                        if !label.matches(query, &entry.session_id, &entry.source) {
                            continue;
                        }
                        any = true;
                        if let Some(next) = Self::session_row(ui, entry, &label, archived) {
                            *action = Some(next);
                        }
                    }
                    if !any {
                        ui.label(theme::secondary("No matching reviews"));
                    }
                }
            });
        self.footer(ui, action);
    }

    pub(super) fn recent_folders(&self, ui: &mut Ui) {
        let palette = theme::palette(ui);
        ui.label(theme::title("Recent folders", 15.));
        ui.label(theme::secondary("Drag into either folder field"));
        let paths = WorkspaceOperation::recent_paths(&self.form.workspace, &self.form.sessions);
        ScrollArea::vertical()
            .id_salt("recent-folders")
            .max_height(132.)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if paths.is_empty() {
                    ui.label(theme::secondary("No recent folders yet"));
                }
                for path in paths {
                    let id = ui.make_persistent_id(("recent-folder", &path));
                    let caption = Path::new(&path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&path);
                    ui.dnd_drag_source(id, RecentFolderDrag(path.clone()), |ui| {
                        ui.horizontal(|ui| {
                            ReviewIcon::Folder.inline(ui, 16., palette.muted_color());
                            ui.vertical(|ui| {
                                ui.add(Label::new(theme::title(caption, 14.)).truncate());
                                theme::path_tail(ui, &path, 3);
                            });
                        });
                    })
                    .response
                    .on_hover_text(&path);
                }
            });
        ui.add_space(8.);
        ui.separator();
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Retained for launcher_input tests while live UI renders via PortalShell"
        )
    )]
    fn footer(&self, ui: &mut Ui, action: &mut Option<Action>) {
        ui.separator();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let narrow = ui.available_width() < 218.;
            if self.picker.is_none() && CommandPalette::button(ui, narrow) {
                *action = Some(Action::Commands);
            }
        });
    }

    pub(super) fn session_row(
        ui: &mut Ui,
        entry: &SessionListEntry,
        label: &ReviewLabel,
        archived: bool,
    ) -> Option<Action> {
        let palette = theme::palette(ui);
        let title = &label.title;
        let id = entry.session_id.as_str();
        let row = Frame::new().inner_margin(8).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.;
            ui.add(Label::new(theme::title(title, 15.)).truncate());
            ui.add(Label::new(theme::secondary(&label.detail)).truncate());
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
                        .color(palette.muted_color()),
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
            ui.painter().rect_filled(
                response.rect,
                6.,
                palette.accent_color().gamma_multiply(0.09),
            );
        }
        let source = entry
            .source
            .folders
            .as_ref()
            .map_or_else(|| entry.source.repo_path.clone(), ReviewLabel::folder_tip);
        let response = response.on_hover_text(format!("{id}\n{source}\n{}", entry.updated_at));
        let mut archive = false;
        response.context_menu(|ui| {
            if ui
                .button(if archived {
                    "Restore review"
                } else {
                    "Archive review"
                })
                .clicked()
            {
                archive = true;
                ui.close();
            }
        });
        // An explicit mouse action is also visible without opening the menu.
        ui.horizontal(|ui| {
            if archived {
                ui.label(theme::secondary("Archived"));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                archive |= ui
                    .small_button(if archived { "Restore" } else { "Archive" })
                    .clicked();
            });
        });
        if archive {
            Some(Action::Archive(entry.session_id.clone(), !archived))
        } else if response.clicked() {
            Some(Action::Resume(entry.session_id.clone()))
        } else {
            None
        }
    }
}
