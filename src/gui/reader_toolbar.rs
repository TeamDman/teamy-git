use super::AttachedReviewSession;
use super::ReviewGuiApp;
use super::ReviewIcon;
use super::UiAction;
use super::theme;
use crate::domain::RenderMode;
use eframe::egui::Align;
use eframe::egui::Button;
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
        if let Some(pair) = &source.folders {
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
        let repo = Path::new(&source.repo_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&source.repo_path)
            .trim_end_matches(".git");
        source
            .pr_number
            .map_or_else(|| repo.to_owned(), |n| format!("{repo}   #{n}"))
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
                let mode = match self.state.view.render_mode {
                    RenderMode::RenderedMarkdown => "Show source",
                    RenderMode::PlainSource => "Show Markdown",
                };
                if ui
                    .button(mode)
                    .on_hover_text("Toggle source and preview   Ctrl+Shift+M")
                    .clicked()
                {
                    self.action(UiAction::ToggleRenderMode, notice);
                }
                if self.state.active_selection.is_some()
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
                    ui.add(Label::new(theme::title(&title, 17.)).truncate())
                        .on_hover_text(title);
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

    fn start_comment(&mut self, notice: &mut Option<String>) {
        if !self.state.view.drafts_visible {
            self.action(UiAction::ToggleDrafts, notice);
        }
        if self.state.view.drafts_visible
            && let Some(anchor) = &self.state.active_selection
        {
            self.state.editor.start_new(anchor.clone());
        }
    }

    pub(super) fn status(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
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
                if ui
                    .add(Button::new("Next  →").frame_when_inactive(false))
                    .on_hover_text("Next changed file   Backtick")
                    .clicked()
                {
                    self.action(UiAction::NextChangedFile, notice);
                }
                let position = self
                    .state
                    .files
                    .iter()
                    .position(|f| Some(&f.path) == self.state.view.selected_file.as_ref())
                    .map_or(0, |i| i + 1);
                ui.label(
                    theme::secondary(format!("{position} of {}", self.state.files.len())).size(13.),
                );
                if ui
                    .add(Button::new("←  Previous").frame_when_inactive(false))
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
                let view = format!(
                    "{}  /  {}",
                    self.state.session.session_id, self.state.view.view_id
                );
                ui.add(Label::new(theme::secondary(&view).size(13.)).truncate())
                    .on_hover_text(view);
            });
        });
    }

    pub(super) fn tabs(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let Some(current) = &self.state.view.selected_file else {
            return;
        };
        let mut chosen = None;
        if self.state.view.open_tabs.len() > 1 {
            ScrollArea::horizontal()
                .id_salt("open-files")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for tab in &self.state.view.open_tabs {
                            let active = tab == current;
                            let button =
                                Button::selectable(active, tab.file_name()).min_size(vec2(0., 30.));
                            if ui.add(button).on_hover_text(tab.as_str()).clicked() && !active {
                                chosen = Some(tab.clone());
                            }
                        }
                    });
                });
        }
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(file) = self.state.files.iter().find(|f| &f.path == current) {
                    if file.deleted_line_count > 0 {
                        ui.colored_label(theme::ERROR, format!("−{}", file.deleted_line_count));
                    }
                    if file.added_line_count > 0 {
                        ui.colored_label(theme::ADDED, format!("+{}", file.added_line_count));
                    }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(theme::secondary(current.as_str())).truncate())
                        .on_hover_text(current.as_str());
                });
            });
        });
        if let Some(path) = chosen
            && let Err(e) = self.state.select_file(path, None)
        {
            *notice = Some(e.to_string());
        }
    }
}
