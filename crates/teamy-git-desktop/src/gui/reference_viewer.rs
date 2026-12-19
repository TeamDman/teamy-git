use super::LinkPicker;
use super::MarkdownPosition;
use super::PickerAction;
use super::ReviewBody;
use super::markdown_panes;
use super::reference_source::ReferenceSource;
use super::theme;
use crate::document::ReviewDocument;
use crate::domain::LineEnding;
use crate::domain::RenderMode;
use crate::domain::WordWrap;
use crate::operations::FilesPreviewReport;
use crate::operations::OperationError;
use crate::window_ipc::BrowseAction;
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
use eframe::egui::RichText;
use eframe::egui::Ui;
use eframe::egui::Vec2;
use eframe::egui::vec2;

#[derive(Debug)]
pub(super) struct ReferenceViewer {
    pub report: FilesPreviewReport,
    pub links: Option<Box<LinkPicker>>,
    document: Option<ReviewDocument>,
    position: MarkdownPosition,
    mode: RenderMode,
    source: ReferenceSource,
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
            mode,
            report,
            links: None,
            source: ReferenceSource::default(),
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
        if mode == RenderMode::SplitMarkdown && self.report.focus.is_some() {
            self.reveal()?;
        }
        self.error = None;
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

    pub fn reveal(&mut self) -> Result<(), OperationError> {
        if self.report.focus.is_none() {
            return Err(OperationError::InvalidInput {
                detail: "The reference does not specify a line or heading.".into(),
            });
        }
        self.source.reveal = true;
        self.position = MarkdownPosition::jump(self.report.heading);
        if self.report.heading.is_none() {
            if self.mode == RenderMode::SplitMarkdown {
                let byte = self
                    .report
                    .focus
                    .and_then(|r| self.report.lines.get(r.start_line.checked_sub(1)?))
                    .and_then(|line| line.head_bytes)
                    .map(|r| r.start);
                self.position.follow_source(byte);
            } else {
                self.mode = RenderMode::PlainSource;
            }
        }
        self.error = None;
        Ok(())
    }

    pub fn snapshot(&self) -> PreviewSnapshot {
        PreviewSnapshot {
            link: self.report.link,
            commit: self.report.commit.clone(),
            path: self.report.path.clone(),
            mode: self.mode,
            wrap: self.source.wrap,
            focus: self.report.focus,
            line_count: self.report.line_count,
        }
    }

    fn header(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(theme::title("Pinned reference", 20.));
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
            if let Some(focus) = self.report.focus {
                ui.label(
                    RichText::new(if focus.start_line == focus.end_line {
                        format!("L{}", focus.start_line)
                    } else {
                        format!("L{}–{}", focus.start_line, focus.end_line)
                    })
                    .color(theme::ACCENT)
                    .monospace(),
                );
            }
            ui.add(Label::new(theme::title(self.report.path.as_str(), 16.)).truncate())
                .on_hover_text(self.report.path.as_str());
        });
    }

    pub fn show(&mut self, ctx: &Context) -> Option<PickerAction> {
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(18.)
            .fill(theme::CANVAS);
        let show_source = self.mode != RenderMode::RenderedMarkdown;
        let toggle = show_source && ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::Z));
        let mut action = toggle.then(|| {
            PreviewAction::SetWrap(if self.source.wrap.enabled(self.document.is_some()) {
                WordWrap::Off
            } else {
                WordWrap::On
            })
        });
        let mut return_to = None;
        let modal = theme::modal("pinned-reference")
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 94.).min(1080.));
                self.header(ui);
                if let Some(error) = &self.error {
                    ui.colored_label(theme::WARNING, error);
                }
                ui.add_space(4.);
                Frame::new()
                    .fill(theme::RAIL)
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
                    if self.report.link.is_none() {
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
                    if self.report.focus.is_some() && ui.button("Show cited lines").clicked() {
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
                let [mut source, mut preview] = markdown_panes::split(ui);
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
