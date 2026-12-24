use super::ReviewLabel;
use super::UiAction;
use super::VariantViewer;
use super::diff_menu;
use super::review_body::ReviewBody;
use super::theme;
use crate::domain::DiffSide;
use crate::domain::GitFileMode;
use crate::domain::SessionId;
use crate::domain::SourceTarget;
use crate::operations::ComparedPath;
use crate::operations::VariantSource;
use crate::window_ipc::CompareAction;
use crate::window_ipc::VariantAction as Action;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::ComboBox;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::Ui;
use std::collections::BTreeMap;

impl VariantViewer {
    pub fn show(
        &mut self,
        ctx: &Context,
        path: &ComparedPath,
        titles: &BTreeMap<SessionId, ReviewLabel>,
        error: Option<&str>,
    ) -> Option<CompareAction> {
        if self.methods.is_some() {
            return self.show_methods(ctx, error).map(CompareAction::Variants);
        }
        let palette = theme::palette_from_ctx(ctx);
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(if ctx.viewport_rect().height() < 560. {
                12.
            } else {
                18.
            })
            .fill(palette.canvas_color());
        let modal = theme::modal("version-diff").frame(frame).show(ctx, |ui| {
            ui.set_width((ctx.viewport_rect().width() - 72.).min(1540.));
            ui.set_height((ctx.viewport_rect().height() - 72.).min(990.));
            let mut action = self.shortcuts(ui);
            ui.horizontal(|ui| {
                if ui.button("←  Results   Esc").clicked() {
                    action = Some(Action::Dismiss);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(change) = diff_menu::options(ui, self.rows.settings) {
                        action = Some(Action::Set(change));
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(Label::new(theme::title(path.path.file_name(), 18.)).truncate())
                            .on_hover_text(path.path.as_str());
                    });
                });
            });
            let pair = self.choose_pair(ui, path, titles);
            action = action.or(pair);
            let class_action = self.class_controls(ui);
            action = action.or(class_action);
            let navigation = self.controls(ui);
            if action.is_none() {
                action = navigation;
            }
            if let Some(message) = error.or(self.notice.as_deref()) {
                ui.add(
                    Label::new(theme::secondary(message).color(palette.warning_color())).truncate(),
                )
                .on_hover_text(message);
            }
            ui.separator();
            let salt = (
                &self.info.path,
                &self.info.left.session_id,
                &self.info.right.session_id,
                self.info.side,
                self.class.as_ref().map(|class| class.selection.clone()),
            );
            ui.push_id(salt, |ui| {
                ReviewBody::variants(
                    ui,
                    &self.diff,
                    &mut self.cursor,
                    &mut self.rows,
                    self.info.path.is_markdown(),
                );
            });
            action
        });
        if modal.should_close() {
            Some(CompareAction::Variants(Action::Dismiss))
        } else {
            modal.inner.map(CompareAction::Variants)
        }
    }

    fn shortcuts(&mut self, ui: &Ui) -> Option<Action> {
        let key = |mods, key| ui.input_mut(|i| i.consume_key(mods, key));
        if key(Modifiers::COMMAND, Key::G) {
            self.cursor.prompt();
        }
        if !self.diff.changes.is_empty() {
            if key(Modifiers::SHIFT, Key::F7) {
                return Some(Action::Jump(SourceTarget::Previous));
            }
            if key(Modifiers::NONE, Key::F7) {
                return Some(Action::Jump(SourceTarget::Next));
            }
        }
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        let toggle = if key(shift, Key::S) {
            UiAction::ToggleSplit
        } else if key(shift, Key::H) {
            UiAction::ToggleContext
        } else if key(Modifiers::ALT, Key::Z) {
            UiAction::ToggleWrap
        } else {
            return None;
        };
        let settings = self.rows.settings;
        Some(Action::Set(diff_menu::toggle_change(
            toggle,
            settings,
            settings.wrap.enabled(self.info.path.is_markdown()),
        )))
    }

    fn choose_pair(
        &self,
        ui: &mut Ui,
        path: &ComparedPath,
        titles: &BTreeMap<SessionId, ReviewLabel>,
    ) -> Option<Action> {
        let mut left = self.info.left.session_id.clone();
        let mut right = self.info.right.session_id.clone();
        let mut side = self.info.side;
        let mut swap = false;
        ui.horizontal(|ui| {
            let width = ((ui.available_width() - 234.) * 0.5).min(430.);
            left = Self::choice(ui, width, &self.info.left, &self.info.right, path, titles);
            swap = ui
                .button("Swap")
                .on_hover_text("Exchange left and right")
                .clicked();
            right = Self::choice(ui, width, &self.info.right, &self.info.left, path, titles);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.selectable_value(&mut side, DiffSide::Base, "Bases")
                    .on_hover_text("Compare original files at the two pinned merge bases");
                ui.selectable_value(&mut side, DiffSide::Head, "Heads")
                    .on_hover_text("Compare the resulting files at the two pinned heads");
            });
        });
        if swap {
            return Some(Action::Swap);
        }
        (self.info.left.session_id != left
            || self.info.right.session_id != right
            || self.info.side != side)
            .then(|| Action::Show {
                path: Some(path.path.clone()),
                left: Some(left),
                right: Some(right),
                side: Some(side),
                class: None,
            })
    }

    fn choice(
        ui: &mut Ui,
        width: f32,
        source: &VariantSource,
        other: &VariantSource,
        path: &ComparedPath,
        titles: &BTreeMap<SessionId, ReviewLabel>,
    ) -> SessionId {
        let mut selected = source.session_id.clone();
        let group = path
            .variants
            .iter()
            .position(|v| v.sessions.contains(&selected))
            .unwrap_or_default()
            + 1;
        let name = &titles[&selected].button;
        let text = if source.mode.is_none() {
            format!("{group}   {name}   ·   Absent")
        } else {
            format!("{group}   {name}")
        };
        let tip = source
            .blob_id
            .as_ref()
            .map_or_else(|| "Absent on this side".to_string(), ToString::to_string);
        ComboBox::from_id_salt(("version-choice", &source.session_id))
            .selected_text(text)
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                for (i, v) in path.variants.iter().enumerate() {
                    for id in &v.sessions {
                        let title = format!("{}   {}", i + 1, titles[id].button);
                        ui.add_enabled_ui(id != &other.session_id, |ui| {
                            ui.selectable_value(&mut selected, id.clone(), title)
                                .on_hover_text(id.as_str());
                        });
                    }
                }
            })
            .response
            .on_hover_text(format!("{}\n{}\n{tip}", source.session_id, source.path));
        selected
    }

    fn controls(&mut self, ui: &mut Ui) -> Option<Action> {
        let palette = theme::palette(ui);
        let summary = &self.info;
        let mut target = None;
        ui.horizontal(|ui| {
            if summary.change_count == 0 {
                let label = if summary.left.mode.is_none() && summary.right.mode.is_none() {
                    "Absent in both versions"
                } else if summary.aligned_crlf_lines > 0 {
                    "CRLF and LF aligned"
                } else if self.class.is_some() {
                    if summary.same_entry() {
                        "Identical class bytes"
                    } else {
                        "Same listing · Different class bytes"
                    }
                } else if summary.same_entry() {
                    "Same text and file mode"
                } else {
                    "Same text · Different entries"
                };
                ui.label(theme::secondary(label).color(palette.accent_color()));
            } else {
                ui.label(
                    theme::secondary(format!("+{}", summary.added_line_count))
                        .color(palette.added_color()),
                );
                ui.label(
                    theme::secondary(format!("−{}", summary.deleted_line_count))
                        .color(palette.error_color()),
                );
            }
            if summary.aligned_crlf_lines > 0 {
                ui.label(theme::secondary(format!(
                    "{} EOL",
                    summary.aligned_crlf_lines
                )))
                .on_hover_text("Lines matched across CRLF and LF");
            }
            let left = summary.left.mode;
            let right = summary.right.mode;
            if left != right {
                let mode = |mode: Option<GitFileMode>| mode.map_or("Absent", |m| m.description());
                ui.label(theme::secondary(format!("{} → {}", mode(left), mode(right))).size(12.));
            } else if summary.left.path != summary.right.path {
                ui.label(theme::secondary("Different names"))
                    .on_hover_text(format!("{} → {}", summary.left.path, summary.right.path));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(jump) = self.cursor.variant_target(ui, &mut self.notice) {
                    target = Some(jump);
                }
                if summary.change_count > 0 {
                    if ui
                        .add(Button::new("Next  ↓").frame_when_inactive(false))
                        .on_hover_text("Next change   F7")
                        .clicked()
                    {
                        target = Some(SourceTarget::Next);
                    }
                    let position = self.diff.position(self.cursor.row);
                    ui.label(theme::secondary(position.change.map_or_else(
                        || format!("{} changes", position.change_count),
                        |n| format!("{n} of {}", position.change_count),
                    )));
                    if ui
                        .add(Button::new("↑  Previous").frame_when_inactive(false))
                        .on_hover_text("Previous change   Shift+F7")
                        .clicked()
                    {
                        target = Some(SourceTarget::Previous);
                    }
                }
            });
        });
        target.map(Action::Jump)
    }
}
