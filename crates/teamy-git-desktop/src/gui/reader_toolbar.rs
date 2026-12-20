use super::AttachedReviewSession;
use super::CommandPalette;
use super::ReviewGuiApp;
use super::ReviewIcon;
use super::ReviewLabel;
use super::UiAction;
use super::markdown_panes;
use super::theme;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::TabAction;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Checkbox;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::path::Path;

impl AttachedReviewSession {
    fn source_title(&self) -> String {
        let source = &self.state.session.source;
        if let Some(jars) = &source.jars {
            let (base, head) = jars.names();
            return jars.target.as_ref().map_or_else(
                || format!("{base}   →   {head}"),
                |target| format!("{target}   ·   {base}   →   {head}"),
            );
        }
        if let Some(pair) = &source.folders {
            if let Some(pin) = &pair.base_git {
                let label = ReviewLabel::new(&self.state.session.session_id, source);
                return format!("{}   →   {}", pin.revision, label.title);
            }
            let before = Path::new(&pair.base);
            let after = Path::new(&pair.head);
            if let Some(common) = before.ancestors().find(|path| after.starts_with(path)) {
                let short = |path: &Path| {
                    let tail = path.strip_prefix(common).unwrap_or(path);
                    if tail.as_os_str().is_empty() {
                        ".".to_owned()
                    } else {
                        tail.display().to_string()
                    }
                };
                return format!("{}   →   {}", short(before), short(after));
            }
            return format!("{}   →   {}", pair.base, pair.head);
        }
        let repo = source.repository_name();
        match source.pr_number {
            Some(n) => format!("{repo}   #{n}"),
            None => repo,
        }
    }

    pub(super) fn toolbar(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        sessions: &mut bool,
    ) {
        ui.horizontal(|ui| {
            ReviewIcon::Branch.inline(ui, 22., theme::ACCENT);
            *sessions = ui
                .add_enabled(
                    !self.state.editor.dirty,
                    Button::new("Reviews").frame_when_inactive(false),
                )
                .on_disabled_hover_text(ReviewGuiApp::DIRTY_HINT)
                .on_hover_text("Start or resume a review   Ctrl+O")
                .clicked();
            ui.separator();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let draft_count = self.state.session.drafts.len();
                let marker = if self.state.editor.dirty { "  *" } else { "" };
                if ui
                    .add(Button::selectable(
                        self.state.view.drafts_visible,
                        format!("Drafts  {draft_count}{marker}"),
                    ))
                    .on_hover_text("Show or hide local drafts   Ctrl+Shift+D")
                    .clicked()
                {
                    self.action(UiAction::ToggleDrafts, notice);
                }
                if ui
                    .add(Button::selectable(
                        self.state.view.explorer_visible,
                        format!("Files  {}", self.state.files.len()),
                    ))
                    .on_hover_text("Show or hide changed files   Ctrl+Shift+E")
                    .clicked()
                {
                    self.action(UiAction::ToggleExplorer, notice);
                }
                if ui.add_enabled(self.state.document.is_some(),Button::selectable(self.state.find_bar.is_some(),"Find")).on_hover_text("Find in this file   Ctrl+F").clicked(){
                    self.action(UiAction::FindText,notice);
                }
                if ui.button("Checks")
                    .on_hover_text("Review questions for the filtered files   F8")
                    .clicked()
                {
                    self.action(UiAction::ReviewChecks, notice);
                }
                if self.state.markdown().is_some() && ui.button("Links")
                    .on_hover_text("Browse links   Ctrl+K\nJump to a heading   Ctrl+Shift+O\nFollow a link   Ctrl+click").clicked(){
                    self.action(UiAction::ShowLinks,notice);
                }
                if self.state.supports_definitions() &&
                    ui.button("Symbols")
                        .on_hover_text("Find a declaration   Ctrl+T\nGo to definition   F12 or Ctrl+click\nFile outline   Ctrl+Shift+O")
                        .clicked()
                {
                    self.action(UiAction::FindSymbol, notice);
                }
                if self.state.can_preview_markdown()
                    && let Some(mode) = markdown_panes::choose(ui,self.state.view.render_mode)
                    && let Err(e) = self.state.set_render_mode(mode,None) {
                    *notice = Some(e.to_string());
                }
                if ui.is_enabled() && self.state.active_selection.is_some()
                    && !self.state.editor.dirty
                    && (ui
                        .button("Comment")
                        .on_hover_text("Comment on selection   Ctrl+Enter")
                        .clicked()
                        || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)))
                {
                    self.start_comment(notice);
                }
                let title = self.source_title();
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let source=&self.state.session.source;
                    ui.add(Label::new(theme::title(&title, 17.)).truncate())
                        .on_hover_text(if let Some(pair)=&source.jars{ReviewLabel::jar_tip(pair)}else{source.folders.as_ref().map_or(title,ReviewLabel::folder_tip)});
                });
            });
        });
        if let Some(message) = notice.as_ref() {
            if ui
                .horizontal_wrapped(|ui| {
                    ui.colored_label(theme::WARNING, message);
                    ui.button("Dismiss").clicked()
                })
                .inner
            {
                *notice = None;
            }
        } else if let Some(error) = &self.state.selection_error
            && !self.state.view.drafts_visible
        {
            ui.colored_label(theme::WARNING, error);
        }
    }

    pub(super) fn start_comment(&mut self, notice: &mut Option<String>) {
        if !self.state.view.drafts_visible {
            self.action(UiAction::ToggleDrafts, notice);
        }
        if self.state.view.drafts_visible
            && let Some(anchor) = &self.state.active_selection
        {
            self.state.editor.start_new(anchor.clone());
        }
    }

    pub(super) fn status(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        commands: &mut bool,
        compare: &mut bool,
    ) {
        let compact = ui.available_width() < 950.;
        ui.horizontal(|ui| {
            ReviewIcon::Lock.inline(ui, 15., theme::MUTED);
            ui.label(theme::secondary("Read only").size(13.));
            let comparison = &self.state.session.comparison;
            ui.label(
                RichText::new(format!(
                    "{:.8}..{:.8}",
                    comparison.merge_base.as_str(),
                    comparison.head.as_str()
                ))
                .monospace()
                .size(13.)
                .color(theme::MUTED),
            )
            .on_hover_text(format!(
                "Base  {}\nMerge base  {}\nHead  {}",
                comparison.base, comparison.merge_base, comparison.head
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                *commands = CommandPalette::button(ui, compact);
                *compare = ui
                    .add_enabled(
                        !self.state.editor.dirty,
                        Button::new(if compact { "F6" } else { "Compare   F6" })
                            .frame_when_inactive(false),
                    )
                    .on_disabled_hover_text(ReviewGuiApp::DIRTY_HINT)
                    .on_hover_text("Compare saved reviews   F6")
                    .clicked();
                ui.separator();
                if ui
                    .add_enabled(
                        !self.state.matching_files.is_empty(),
                        Button::new("Next  →").frame_when_inactive(false),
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
                    |i| format!("{} of {count}", i + 1),
                );
                ui.label(theme::secondary(position).size(13.))
                    .on_hover_text("Position in the filtered file list");
                if ui
                    .add_enabled(
                        !self.state.matching_files.is_empty(),
                        Button::new("←  Previous").frame_when_inactive(false),
                    )
                    .on_hover_text("Previous changed file   Shift+Backtick")
                    .clicked()
                {
                    self.action(UiAction::PreviousChangedFile, notice);
                }
                ui.separator();
                if ui
                    .add(Button::new("Reload").frame_when_inactive(false))
                    .on_hover_text("Reload saved state   Ctrl+R")
                    .clicked()
                {
                    self.action(UiAction::ReloadFromStore, notice);
                }
                let id = &self.state.session.session_id;
                let view = &self.state.view.view_id;
                let shown = format!("{}  /  {view}", ReviewLabel::short_id(id));
                ui.add(Label::new(theme::secondary(shown).size(13.)).truncate())
                    .on_hover_text(format!("{id}  /  {view}"));
            });
        });
    }

    fn file_tabs(&mut self, ui: &mut Ui, notice: &mut Option<String>, current: &RepoRelativePath) {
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
                            theme::SELECTED
                        } else {
                            theme::SURFACE
                        };
                        let row = Frame::new().fill(frame).corner_radius(6.).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.;
                                let label = if active {
                                    RichText::new(tab.file_name()).color(theme::ACCENT)
                                } else {
                                    RichText::new(tab.file_name())
                                };
                                let name = Button::new(label)
                                    .min_size(vec2(0., 29.))
                                    .frame_when_inactive(false)
                                    .truncate();
                                let response = ui
                                    .scope(|ui| {
                                        ui.set_max_width(width);
                                        ui.add(name)
                                    })
                                    .inner
                                    .on_hover_text(tab.as_str());
                                if response.clicked() && !active {
                                    chosen = Some(tab.clone());
                                }
                                response.context_menu(|ui| {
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
            ui.colored_label(theme::ERROR, format!("−{deleted}"));
        }
        if added > 0 {
            ui.colored_label(theme::ADDED, format!("+{added}"));
        }
    }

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
            if let Some(current) = self.state.view.selected_file.clone() {
                self.file_tabs(ui, notice, &current);
            } else {
                self.last_painted_tab = None;
            }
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
                    ui.add(Label::new(theme::secondary(current.as_str())).truncate())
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
