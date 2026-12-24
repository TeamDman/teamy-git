use super::AttachedReviewSession;
use super::CommandPalette;
use super::ReviewGuiApp;
#[cfg(test)]
use super::ReviewIcon;
use super::UiAction;
use super::compact_name;
use super::markdown_panes;
use super::theme;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
#[cfg(test)]
use crate::domain::TabAction;
use crate::window_ipc::FindAction;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Checkbox;
use eframe::egui::FontId;
#[cfg(test)]
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
#[cfg(test)]
use eframe::egui::RichText;
#[cfg(test)]
use eframe::egui::ScrollArea;
#[cfg(test)]
use eframe::egui::TextWrapMode;
use eframe::egui::Ui;
#[cfg(test)]
use eframe::egui::vec2;

impl AttachedReviewSession {
    /// Right-aligned review actions rendered cleanly inside the shell Resource Header
    /// for review-level sections (`Overview`, `Files`, `Drafts`, `Checks`).
    pub(super) fn show_resource_header_actions(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        commands: &mut bool,
        compare: &mut bool,
        in_files_section: bool,
    ) {
        let compact = ui.available_width() < 560.;
        *commands = CommandPalette::button(ui, compact);
        *compare = ui
            .add_enabled(
                !self.state.editor.dirty,
                Button::new(if compact { "F6" } else { "Compare" }).frame_when_inactive(false),
            )
            .on_disabled_hover_text(ReviewGuiApp::DIRTY_HINT)
            .on_hover_text("Compare saved reviews   F6")
            .clicked();
        if ui
            .add(Button::new("Reload").frame_when_inactive(false))
            .on_hover_text("Reload saved state   Ctrl+R")
            .clicked()
        {
            self.action(UiAction::ReloadFromStore, notice);
        }
        if !in_files_section {
            return;
        }
        if ui
            .add(Button::new("Search files").frame_when_inactive(false))
            .on_hover_text("Search text across changed files   Ctrl+Shift+F")
            .clicked()
        {
            self.action(UiAction::SearchFiles, notice);
        }
        if ui
            .add(Button::new("Browse all").frame_when_inactive(false))
            .on_hover_text("Browse pinned files, including unchanged files   Ctrl+U")
            .clicked()
        {
            self.action(UiAction::BrowseHead, notice);
        }
    }

    /// Right-aligned single-file actions rendered inside the `ReviewFile` Resource Header.
    /// Returns a destination path when the user clicks `← Prev` or `Next →` so the shell
    /// updates the active tab cleanly.
    pub(super) fn show_file_header_actions(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        commands: &mut bool,
        compare: &mut bool,
    ) -> Option<RepoRelativePath> {
        let compact = ui.available_width() < 560.;
        *commands = CommandPalette::button(ui, compact);
        *compare = ui
            .add_enabled(
                !self.state.editor.dirty,
                Button::new(if compact { "F6" } else { "Compare" }).frame_when_inactive(false),
            )
            .on_disabled_hover_text(ReviewGuiApp::DIRTY_HINT)
            .on_hover_text("Compare saved reviews   F6")
            .clicked();
        if ui
            .add(Button::new("Reload").frame_when_inactive(false))
            .on_hover_text("Reload saved state   Ctrl+R")
            .clicked()
        {
            self.action(UiAction::ReloadFromStore, notice);
        }
        let draft_count = self.state.session.drafts.len();
        let marker = if self.state.editor.dirty { " *" } else { "" };
        if ui
            .add(Button::selectable(
                self.inline_drafts_open,
                format!("Drafts {draft_count}{marker}"),
            ))
            .on_hover_text("Toggle local drafts drawer beside this file   Ctrl+Shift+D")
            .clicked()
        {
            self.inline_drafts_open = !self.inline_drafts_open;
        }
        if ui
            .add_enabled(
                self.state.document.is_some(),
                Button::selectable(self.state.find_bar.is_some(), "Find"),
            )
            .on_hover_text("Find in this file   Ctrl+F")
            .clicked()
            && let Err(error) = self.state.find(FindAction::Toggle)
        {
            *notice = Some(error.to_string());
        }
        if self.state.markdown().is_some()
            && ui
                .button("Links")
                .on_hover_text(
                    "Browse links   Ctrl+K\nJump to a heading   Ctrl+Shift+O\nFollow a link   Ctrl+click",
                )
                .clicked()
        {
            self.action(UiAction::ShowLinks, notice);
        }
        if (self.state.sfm_definition_available() || self.sfm_definition.open)
            && ui
                .add(Button::selectable(self.sfm_definition.open, "Definition"))
                .on_hover_text("Follow the Java caret using SFM")
                .clicked()
        {
            self.sfm_definition.open = !self.sfm_definition.open;
        }
        if self.state.supports_definitions()
            && ui
                .button("Symbols")
                .on_hover_text(
                    "Find a declaration   Ctrl+T\nGo to definition   F12 or Ctrl+click\nFile outline   Ctrl+Shift+O",
                )
                .clicked()
        {
            self.action(UiAction::FindSymbol, notice);
        }
        if self.state.can_preview_markdown()
            && let Some(mode) = markdown_panes::choose(ui, self.state.view.render_mode)
            && let Err(e) = self.state.set_render_mode(mode, None)
        {
            *notice = Some(e.to_string());
        }
        if ui.is_enabled()
            && self.state.active_selection.is_some()
            && !self.state.editor.dirty
            && (ui
                .button("Comment")
                .on_hover_text("Comment on selection   Ctrl+Enter")
                .clicked()
                || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)))
        {
            self.start_comment(notice);
        }
        if let Some(status) = self.state.review_progress().selected {
            let mut reviewed = status == ReviewStatus::Reviewed;
            let dirty = self.state.editor.dirty;
            if ui
                .add_enabled(!dirty, Checkbox::new(&mut reviewed, "Reviewed"))
                .on_hover_text("Toggle reviewed for this file   V")
                .on_disabled_hover_text("Finish editing the draft before marking the file.")
                .changed()
            {
                self.action(UiAction::ToggleReviewed, notice);
            }
        }
        self.show_file_header_stepper(ui)
    }

    fn show_file_header_stepper(&self, ui: &mut Ui) -> Option<RepoRelativePath> {
        let mut step_to = None;
        // Shell-driven Prev / Next file stepper (note right-to-left layout order).
        let can_step = !self.state.matching_files.is_empty() && !self.state.editor.dirty;
        if ui
            .add_enabled(can_step, Button::new("Next →").frame_when_inactive(false))
            .on_hover_text("Next changed file   Backtick")
            .clicked()
        {
            step_to = self.adjacent_changed_file(true);
        }
        let count = self.state.matching_files.len();
        let position = self.state.file_position().map_or_else(
            || {
                if count == 1 {
                    "1 file".to_owned()
                } else {
                    format!("{count} files")
                }
            },
            |i| format!("{} / {count}", i + 1),
        );
        ui.label(theme::secondary(position).size(12.))
            .on_hover_text("Position in the changed file list");
        if ui
            .add_enabled(can_step, Button::new("← Prev").frame_when_inactive(false))
            .on_hover_text("Previous changed file   Shift+Backtick")
            .clicked()
        {
            step_to = self.adjacent_changed_file(false);
        }
        step_to
    }

    /// Compact diff-controls strip above a single-file diff (no inner file tabs or inner history).
    pub(super) fn show_file_diff_controls(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let Some(current) = self.state.view.selected_file.clone() else {
            return;
        };
        let narrow = ui.available_width() < 625.0 && self.state.source_position().is_some();
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !narrow {
                    self.state.source_controls(ui, notice);
                }
                self.line_totals(ui);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let shown = compact_name::path(
                        ui,
                        current.as_str(),
                        &FontId::proportional(13.5),
                        ui.available_width() - 4.0,
                    );
                    ui.add(Label::new(theme::secondary(shown)).truncate())
                        .on_hover_text(current.as_str())
                        .context_menu(|ui| {
                            if ui.button("Copy path").clicked() {
                                ui.ctx().copy_text(current.as_str().to_owned());
                                ui.close();
                            }
                        });
                });
            });
        });
        if narrow {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.state.source_controls(ui, notice);
                });
            });
        }
    }

    pub(super) fn show_toolbar_notice(
        ui: &mut Ui,
        notice: &mut Option<String>,
        selection_error: Option<&str>,
        drafts_visible: bool,
    ) {
        let warning = theme::palette(ui).warning_color();
        if let Some(message) = notice.as_ref() {
            if ui
                .horizontal_wrapped(|ui| {
                    ui.colored_label(warning, message);
                    ui.button("Dismiss").clicked()
                })
                .inner
            {
                *notice = None;
            }
        } else if let Some(error) = selection_error
            && !drafts_visible
        {
            ui.colored_label(warning, error);
        }
    }

    pub(super) fn start_comment(&mut self, notice: &mut Option<String>) {
        self.inline_drafts_open = true;
        if !self.state.view.drafts_visible {
            self.action(UiAction::ToggleDrafts, notice);
        }
        if let Some(anchor) = &self.state.active_selection {
            self.state.editor.start_new(anchor.clone());
        }
    }

    #[cfg(test)]
    fn file_tabs(&mut self, ui: &mut Ui, notice: &mut Option<String>, current: &RepoRelativePath) {
        let palette = theme::palette(ui);
        let mut chosen = None;
        let mut action = None;
        let width = (ui.available_width() - 46.).clamp(72., 240.);
        let available = ui.available_width();
        let reveal = self
            .last_painted_tab
            .as_ref()
            .is_none_or(|(last, old_width)| last != current || available < *old_width);
        ScrollArea::horizontal()
            .animated(false)
            .id_salt("open-files")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.spacing_mut().button_padding = vec2(7., 4.);
                    for tab in &self.state.view.open_tabs {
                        let active = tab == current;
                        let frame = if active {
                            palette.selected_color()
                        } else {
                            palette.surface_color()
                        };
                        let row = Frame::new().fill(frame).corner_radius(6.).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.;
                                let name = compact_name::path(
                                    ui,
                                    tab.file_name(),
                                    &FontId::proportional(14.),
                                    width - 18.,
                                );
                                let mut label = RichText::new(name).font(FontId::proportional(14.));
                                let preview = self.state.view.preview_tab.as_ref() == Some(tab);
                                if preview {
                                    label = label.italics();
                                }
                                if active {
                                    label = label.color(palette.accent_color());
                                }
                                let name = Button::new(label)
                                    .min_size(vec2(0., 29.))
                                    .frame_when_inactive(false)
                                    .wrap_mode(TextWrapMode::Extend);
                                let response = ui.add(name).on_hover_text(tab.as_str());
                                if preview && response.double_clicked() {
                                    action = Some(TabAction::Keep(Some(tab.clone())));
                                }
                                if response.clicked() && !active {
                                    chosen = Some(tab.clone());
                                }
                                response.context_menu(|ui| {
                                    if preview && ui.button("Keep open").clicked() {
                                        action = Some(TabAction::Keep(Some(tab.clone())));
                                        ui.close();
                                    }
                                    if ui.button("Close tab").clicked() {
                                        action = Some(TabAction::Close(Some(tab.clone())));
                                        ui.close();
                                    }
                                    if ui.button("Close other tabs").clicked() {
                                        action = Some(TabAction::CloseOthers(Some(tab.clone())));
                                        ui.close();
                                    }
                                    if ui.button("Close all tabs").clicked() {
                                        action = Some(TabAction::CloseAll);
                                        ui.close();
                                    }
                                });
                                if ui
                                    .add(Button::new("×").frame_when_inactive(false))
                                    .on_hover_text(format!("Close {}   Ctrl+W", tab.file_name()))
                                    .clicked()
                                    || response.middle_clicked()
                                {
                                    action = Some(TabAction::Close(Some(tab.clone())));
                                }
                            });
                        });
                        if active && reveal {
                            row.response.scroll_to_me(Some(Align::Center));
                        }
                    }
                });
            });
        self.last_painted_tab = Some((current.clone(), available));
        let result = if let Some(action) = action {
            self.state.tab(action, self.state.view.view_revision)
        } else if let Some(path) = chosen {
            self.state.select_file(path, None)
        } else {
            return;
        };
        if let Err(error) = result {
            *notice = Some(error.to_string());
        }
    }

    #[cfg(test)]
    fn history_buttons(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        ui.scope(|ui| {
            ui.spacing_mut().button_padding.x = 5.;
            ui.spacing_mut().item_spacing.x = 2.;
            ui.horizontal(|ui| {
                for (action, label, hint, point) in [
                    (
                        UiAction::Back,
                        "←",
                        "Back   Alt+Left",
                        self.state.history.back.back().cloned(),
                    ),
                    (
                        UiAction::Forward,
                        "→",
                        "Forward   Alt+Right",
                        self.state.history.forward.back().cloned(),
                    ),
                ] {
                    let tip = point
                        .as_ref()
                        .map_or_else(|| hint.to_owned(), |p| format!("{hint}\n{}", p.path));
                    if ui
                        .add_enabled(
                            point.is_some(),
                            Button::new(label).frame_when_inactive(false),
                        )
                        .on_hover_text(tip)
                        .on_disabled_hover_text(hint)
                        .clicked()
                    {
                        self.action(action, notice);
                    }
                }
            });
        });
    }

    fn line_totals(&self, ui: &mut Ui) {
        let Some(file) = self.state.current_file() else {
            return;
        };
        let palette = theme::palette(ui);
        let mut added = file.added_line_count;
        let mut deleted = file.deleted_line_count;
        if !self.state.view.diff.eol.is_exact()
            && let Some(diff) = self
                .state
                .document
                .as_ref()
                .and_then(|doc| doc.source_diff.as_ref())
            && !diff.base_text_unavailable
        {
            added = diff.added_line_count;
            deleted = diff.deleted_line_count;
            if diff.aligned_crlf_lines > 0 {
                ui.label(theme::secondary(format!(
                    "{} aligned",
                    diff.aligned_crlf_lines
                )))
                .on_hover_text(format!(
                    "{} lines matched across CRLF and LF.\nExact diff   +{}   −{}",
                    diff.aligned_crlf_lines, file.added_line_count, file.deleted_line_count
                ));
            }
        }
        if deleted > 0 {
            ui.colored_label(palette.removed_color(), format!("−{deleted}"));
        }
        if added > 0 {
            ui.colored_label(palette.added_color(), format!("+{added}"));
        }
    }

    #[cfg(test)]
    fn file_stepper(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        if ui
            .add_enabled(
                !self.state.matching_files.is_empty(),
                Button::new("Next →").frame_when_inactive(false),
            )
            .on_hover_text("Next changed file   Backtick")
            .clicked()
        {
            self.action(UiAction::NextChangedFile, notice);
        }
        let count = self.state.matching_files.len();
        let position = self.state.file_position().map_or_else(
            || {
                if count == 1 {
                    "1 match".to_owned()
                } else {
                    format!("{count} matches")
                }
            },
            |i| format!("{} / {count}", i + 1),
        );
        ui.label(theme::secondary(position).size(12.))
            .on_hover_text("Position in the filtered file list");
        if ui
            .add_enabled(
                !self.state.matching_files.is_empty(),
                Button::new("← Prev").frame_when_inactive(false),
            )
            .on_hover_text("Previous changed file   Shift+Backtick")
            .clicked()
        {
            self.action(UiAction::PreviousChangedFile, notice);
        }
    }

    #[cfg(test)]
    pub(super) fn tabs(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        ui.horizontal(|ui| {
            self.history_buttons(ui, notice);
            if ReviewIcon::Folder
                .button(
                    ui,
                    "Browse pinned files, including unchanged files   Ctrl+U",
                )
                .clicked()
            {
                self.action(UiAction::BrowseHead, notice);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.file_stepper(ui, notice);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if let Some(current) = self.state.view.selected_file.clone() {
                        self.file_tabs(ui, notice, &current);
                    } else {
                        self.last_painted_tab = None;
                    }
                });
            });
        });
        let Some(current) = self.state.view.selected_file.clone() else {
            return;
        };
        let narrow = ui.available_width() < 625. && self.state.source_position().is_some();
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(status) = self.state.review_progress().selected {
                    let mut reviewed = status == ReviewStatus::Reviewed;
                    let dirty = self.state.editor.dirty;
                    if ui
                        .add_enabled(!dirty, Checkbox::new(&mut reviewed, "Reviewed"))
                        .on_hover_text("Toggle reviewed for this file   V")
                        .on_disabled_hover_text("Finish editing the draft before marking the file.")
                        .changed()
                    {
                        self.action(UiAction::ToggleReviewed, notice);
                    }
                }
                if !narrow {
                    self.state.source_controls(ui, notice);
                }
                self.line_totals(ui);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let shown = compact_name::path(
                        ui,
                        current.as_str(),
                        &FontId::proportional(14.),
                        ui.available_width() - 4.,
                    );
                    ui.add(Label::new(theme::secondary(shown)).truncate())
                        .on_hover_text(current.as_str());
                });
            });
        });
        if narrow {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.state.source_controls(ui, notice);
                })
            });
        }
    }
}
