use super::DefinitionPicker;
use super::LinkPicker;
use super::MarkdownPosition;
use super::PickerAction;
use super::ReviewBody;
use super::markdown_panes;
use super::reference_jump::ReferenceJump;
use super::reference_source::ReferenceSource;
use super::theme;
use crate::document::ReviewDocument;
use crate::domain::DiffSide;
use crate::domain::LayoutUpdate;
use crate::domain::LineEnding;
use crate::domain::LineRange;
use crate::domain::RenderMode;
use crate::domain::WordWrap;
use crate::operations::FilesPreviewReport;
use crate::operations::OperationError;
use crate::window_ipc::BrowseAction;
use crate::window_ipc::DefinitionAction;
use crate::window_ipc::LinkAction;
use crate::window_ipc::PreviewAction;
use crate::window_ipc::PreviewSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::ComboBox;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::Ui;
use eframe::egui::Vec2;
use eframe::egui::vec2;

#[derive(Debug)]
pub(super) struct ReferenceViewer {
    pub report: FilesPreviewReport,
    pub links: Option<Box<LinkPicker>>,
    pub definition_number: Option<usize>,
    pub definitions: Option<Box<DefinitionPicker>>,
    document: Option<ReviewDocument>,
    position: MarkdownPosition,
    mode: RenderMode,
    source_percent: u8,
    source: ReferenceSource,
    jump: ReferenceJump,
    viewport: Option<Vec2>,
    pub error: Option<String>,
}

impl ReferenceViewer {
    pub fn new(report: FilesPreviewReport) -> Self {
        let document = report.path.is_markdown().then(|| {
            let mut text = String::new();
            for row in &report.lines {
                text.push_str(&row.text);
                text.push_str(match row.ending {
                    LineEnding::Lf => "\n",
                    LineEnding::Crlf => "\r\n",
                    LineEnding::Missing => "",
                });
            }
            ReviewDocument::from_utf8(
                report.path.clone(),
                None,
                report.blob_id.clone(),
                text,
                &[],
                &[],
                RenderMode::RenderedMarkdown,
            )
        });
        let mode = if document.is_some() && (report.focus.is_none() || report.heading.is_some()) {
            RenderMode::RenderedMarkdown
        } else {
            RenderMode::PlainSource
        };
        Self {
            document,
            position: MarkdownPosition::jump(report.heading),
            source_percent: 50,
            mode,
            source: ReferenceSource::new(report.focus),
            jump: ReferenceJump::default(),
            report,
            links: None,
            definition_number: None,
            definitions: None,
            viewport: None,
            error: None,
        }
    }

    pub fn set_mode(&mut self, mode: RenderMode) -> Result<(), OperationError> {
        if mode != RenderMode::PlainSource && self.document.is_none() {
            return Err(OperationError::InvalidInput {
                detail: "Choose a Markdown reference to render.".into(),
            });
        }
        self.mode = mode;
        if self.source.focus.is_some() {
            self.center();
        }
        self.error = None;
        Ok(())
    }

    pub fn set_source_percent(&mut self, percent: u8) -> Result<(), OperationError> {
        LayoutUpdate::validate_source(percent).map_err(|e| OperationError::InvalidInput {
            detail: e.to_string(),
        })?;
        if self.mode != RenderMode::SplitMarkdown {
            self.set_mode(RenderMode::SplitMarkdown)?;
        }
        self.source_percent = percent;
        Ok(())
    }

    pub fn set_wrap(&mut self, wrap: WordWrap) {
        self.source.wrap = wrap;
        self.error = None;
    }

    fn wrap_menu(&self, ui: &mut Ui) -> Option<PreviewAction> {
        let mut next = self.source.wrap;
        let label = |mode| match mode {
            WordWrap::Auto => "Wrap · Auto",
            WordWrap::On => "Wrap · On",
            WordWrap::Off => "Wrap · Off",
        };
        ComboBox::from_id_salt("reference-wrap")
            .width(108.)
            .selected_text(label(next))
            .show_ui(ui, |ui| {
                for mode in [WordWrap::Auto, WordWrap::On, WordWrap::Off] {
                    ui.selectable_value(&mut next, mode, label(mode));
                }
            })
            .response
            .on_hover_text(
                "Wrap source lines in this reference only. Auto wraps Markdown.   Alt+Z",
            );
        (next != self.source.wrap).then_some(PreviewAction::SetWrap(next))
    }

    pub fn go_to(&mut self, lines: LineRange) -> Result<(), OperationError> {
        if lines.start_line == 0
            || lines.start_line > lines.end_line
            || lines.end_line > self.report.line_count
        {
            return Err(OperationError::InvalidInput {
                detail: format!(
                    "Choose a line in this reference (1–{}).",
                    self.report.line_count
                ),
            });
        }
        self.source.focus = Some(lines);
        if self.mode != RenderMode::SplitMarkdown {
            self.mode = RenderMode::PlainSource;
        }
        self.center();
        Ok(())
    }

    pub fn reveal(&mut self) -> Result<(), OperationError> {
        let lines = self.report.focus.or(self.source.focus).ok_or_else(|| {
            OperationError::InvalidInput {
                detail: "The reference does not specify a line or heading.".into(),
            }
        })?;
        self.source.focus = Some(lines);
        if self.report.heading.is_none() && self.mode == RenderMode::RenderedMarkdown {
            self.mode = RenderMode::PlainSource;
        }
        self.center();
        Ok(())
    }

    fn center(&mut self) {
        self.source.reveal = true;
        let heading = self
            .report
            .heading
            .filter(|_| self.source.focus == self.report.focus);
        self.position = MarkdownPosition::jump(heading);
        if heading.is_none() && self.mode != RenderMode::PlainSource {
            let byte = self
                .source
                .focus
                .and_then(|r| {
                    self.report
                        .lines
                        .get(r.start_line.checked_sub(1)?..r.end_line)
                })
                .and_then(|lines| {
                    lines.iter().find_map(|line| {
                        let content = line.text.trim_start();
                        let start = line.bytes(self.report.side)?.start;
                        (!content.is_empty()).then_some(start + line.text.len() - content.len())
                    })
                });
            self.position.follow_source(byte);
        }
        self.error = None;
        self.jump = ReferenceJump::default();
    }

    pub fn snapshot(&self) -> PreviewSnapshot {
        PreviewSnapshot {
            link: self.report.link,
            definition_number: self.definition_number,
            commit: self.report.commit.clone(),
            side: self.report.side,
            path: self.report.path.clone(),
            mode: self.mode,
            source_percent: self.source_percent,
            wrap: self.source.wrap,
            focus: self.source.focus,
            citation: self.report.focus,
            line_count: self.report.line_count,
        }
    }

    fn header(&mut self, ui: &mut Ui) -> Option<PreviewAction> {
        ui.horizontal(|ui| {
            let title = match (self.report.side, self.report.link) {
                (DiffSide::Base, _) => "Base reference",
                (DiffSide::Head, None) => "Head reference",
                (DiffSide::Head, Some(_)) => "Pinned reference",
            };
            ui.label(theme::title(title, 20.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new("Return to review   Esc").frame_when_inactive(false))
                    .clicked()
                {
                    ui.close();
                }
                ui.add(
                    Label::new(theme::secondary(format!(
                        "{}   {}",
                        self.report.repository,
                        self.report.commit.short()
                    )))
                    .truncate(),
                )
                .on_hover_text(self.report.commit.as_str());
            });
        });
        ui.horizontal(|ui| {
            let action = self.jump.show(ui, self.source.focus, &mut self.error);
            let full = self.report.path.as_str();
            let title =
                theme::compact_repo_path(full, if ui.available_width() < 760. { 58 } else { 92 });
            ui.add(Label::new(theme::title(title, 16.)).truncate())
                .on_hover_text(self.report.path.as_str());
            action
        })
        .inner
    }

    pub fn show(&mut self, ctx: &Context) -> Option<PickerAction> {
        let palette = theme::palette_from_ctx(ctx);
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(18.)
            .fill(palette.canvas_color());
        let show_source = self.mode != RenderMode::RenderedMarkdown;
        let toggle = show_source && ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::Z));
        let mut action = toggle.then(|| {
            PreviewAction::SetWrap(if self.source.wrap.enabled(self.document.is_some()) {
                WordWrap::Off
            } else {
                WordWrap::On
            })
        });
        let mut return_to = (self.definitions.is_some()
            && ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft)))
        .then_some(PickerAction::Definition(DefinitionAction::Resume));
        let modal = theme::modal("pinned-reference")
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 94.).min(1080.));
                if let Some(jump) = self.header(ui) {
                    action = Some(jump);
                }
                if let Some(error) = &self.error {
                    ui.colored_label(palette.warning_color(), error);
                }
                ui.add_space(4.);
                Frame::new()
                    .fill(palette.sidebar_color())
                    .corner_radius(6)
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        let max_height = (ctx.viewport_rect().height() - 210.).max(100.);
                        let size = vec2(ui.available_width(), max_height);
                        ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                            ui.set_height(max_height);
                            self.content(ui);
                        });
                    });
                ui.add_space(4.);
                ui.horizontal_wrapped(|ui| {
                    let lines = self.report.line_count;
                    ui.label(theme::secondary(format!("{lines} lines   ·   Read only")));
                    if self.definitions.is_some() {
                        if ui
                            .button("Back to definitions")
                            .on_hover_text("Return to the results   Alt+Left")
                            .clicked()
                        {
                            return_to = Some(PickerAction::Definition(DefinitionAction::Resume));
                        }
                    } else if self.report.link.is_none() {
                        if ui.button("Browse files").clicked() {
                            return_to = Some(PickerAction::Browse(BrowseAction::Resume));
                        }
                    } else if self.links.is_some() && ui.button("Back to links").clicked() {
                        return_to = Some(PickerAction::Links(LinkAction::Resume));
                    }
                    if self.document.is_some()
                        && let Some(mode) = markdown_panes::choose(ui, self.mode)
                    {
                        action = Some(PreviewAction::SetMode(mode));
                    }
                    if show_source && let Some(wrap) = self.wrap_menu(ui) {
                        action = Some(wrap);
                    }
                    let reveal = if self.definition_number.is_some() {
                        "Show definition"
                    } else if self.report.focus.is_some() && self.report.link.is_some() {
                        "Show cited lines"
                    } else {
                        "Show target"
                    };
                    if self.source.focus.is_some() && ui.button(reveal).clicked() {
                        action = Some(PreviewAction::Reveal);
                    }
                });
            });
        // A centered area starts with the dimensions of its previous frame.
        // Run a second layout pass before presenting a resized reference.
        let size = ctx.viewport_rect().size();
        if self.viewport.replace(size) != Some(size) {
            ctx.request_discard("center the resized reference");
        }
        if modal.should_close() {
            Some(PickerAction::Preview(PreviewAction::Dismiss))
        } else {
            return_to.or_else(|| action.map(PickerAction::Preview))
        }
    }

    fn content(&mut self, ui: &mut Ui) {
        match (&self.document, self.mode) {
            (Some(doc), RenderMode::SplitMarkdown) => {
                let key = ui.id().with((&self.report.path, &self.report.blob_id));
                let ([mut source, mut preview], resize) =
                    markdown_panes::split(ui, key, f32::from(self.source_percent) / 100.);
                if let Some(percent) = resize {
                    self.source_percent = percent;
                }
                ReviewBody::reference(&mut preview, doc, &mut self.position);
                self.source.show(&mut source, &self.report);
            }
            (Some(doc), RenderMode::RenderedMarkdown) => {
                ReviewBody::reference(ui, doc, &mut self.position);
            }
            _ => self.source.show(ui, &self.report),
        }
    }
}

#[test]
fn split_reference_follows_the_first_content_in_the_cited_range() {
    use super::test_review::reference_fixture;
    let raw = "First.\r\n\r\n    \r\n  Next.\r\n\r\nLast.";
    let citation = LineRange::new(2, 4).unwrap();
    let mut viewer = reference_fixture(raw, citation);
    viewer.set_mode(RenderMode::SplitMarkdown).unwrap();
    assert_eq!(viewer.position.source, raw.find("Next."));
    viewer.go_to(LineRange::new(5, 6).unwrap()).unwrap();
    assert_eq!(viewer.position.source, raw.find("Last."));
    let before = viewer.snapshot();
    assert!(viewer.go_to(LineRange::new(3, 7).unwrap()).is_err());
    assert_eq!(viewer.snapshot(), before);
    viewer.reveal().unwrap();
    assert_eq!(viewer.position.source, raw.find("Next."));
    assert_eq!(viewer.snapshot().focus, Some(citation));
}
