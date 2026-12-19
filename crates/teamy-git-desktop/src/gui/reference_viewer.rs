use super::LinkPicker;
use super::MarkdownPosition;
use super::PickerAction;
use super::ReviewBody;
use super::markdown_panes;
use super::source_view::source_job;
use super::theme;
use crate::document::ReviewDocument;
use crate::domain::LineEnding;
use crate::domain::RenderMode;
use crate::operations::FilesPreviewReport;
use crate::operations::OperationError;
use crate::window_ipc::BrowseAction;
use crate::window_ipc::LinkAction;
use crate::window_ipc::PreviewAction;
use crate::window_ipc::PreviewSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::iter;
use std::mem;

#[derive(Debug)]
pub(super) struct ReferenceViewer {
    pub report: FilesPreviewReport,
    pub links: Option<Box<LinkPicker>>,
    document: Option<ReviewDocument>,
    position: MarkdownPosition,
    mode: RenderMode,
    reveal: bool,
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
            reveal: true,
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

    pub fn reveal(&mut self) -> Result<(), OperationError> {
        if self.report.focus.is_none() {
            return Err(OperationError::InvalidInput {
                detail: "The reference does not specify a line or heading.".into(),
            });
        }
        self.reveal = true;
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
            focus: self.report.focus,
            line_count: self.report.line_count,
        }
    }

    pub fn show(&mut self, ctx: &Context) -> Option<PickerAction> {
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(18.)
            .fill(theme::CANVAS);
        let mut action = None;
        let mut return_to = None;
        let modal = theme::modal("pinned-reference")
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 94.).min(1080.));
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
                            RichText::new(format!("L{}–{}", focus.start_line, focus.end_line))
                                .color(theme::ACCENT)
                                .monospace(),
                        );
                    }
                    ui.add(Label::new(theme::title(self.report.path.as_str(), 16.)).truncate())
                        .on_hover_text(self.report.path.as_str());
                });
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
                ui.horizontal(|ui| {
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
                    if self.report.focus.is_some() && ui.button("Show cited lines").clicked() {
                        action = Some(PreviewAction::Reveal);
                    }
                });
            });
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
                self.code(&mut source);
            }
            (Some(doc), RenderMode::RenderedMarkdown) => {
                ReviewBody::reference(ui, doc, &mut self.position);
            }
            _ => self.code(ui),
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Preview row positions are bounded to 100,000 lines"
    )]
    fn code(&mut self, ui: &mut Ui) {
        const HEIGHT: f32 = 22.;
        let report = &self.report;
        if report.lines.is_empty() {
            ui.label(theme::secondary("This file is empty."));
            return;
        }
        let max_height = ui.available_height();
        let width = ui.available_width();
        let mut scroll = ScrollArea::both()
            .id_salt(("ref", &report.blob_id))
            .animated(false)
            .min_scrolled_height(max_height)
            .max_height(max_height)
            .auto_shrink([false, false]);
        if mem::take(&mut self.reveal) {
            let row = report.focus.map_or(0, |f| f.start_line.saturating_sub(3));
            scroll = scroll.scroll_offset(vec2(0., row as f32 * HEIGHT));
        }
        ui.spacing_mut().item_spacing.y = 0.;
        ui.spacing_mut().interact_size.y = HEIGHT;
        scroll.show_rows(ui, HEIGHT, report.lines.len(), |ui, rows| {
            for i in rows {
                let line = &report.lines[i];
                let active = report.focus.is_some_and(|range| range.contains_line(i + 1));
                let job = source_job(line, iter::empty());
                let fill = if active { theme::SELECTED } else { theme::RAIL };
                Frame::new().fill(fill).show(ui, |ui| {
                    ui.set_min_width(width);
                    ui.horizontal(|ui| {
                        ui.set_height(HEIGHT);
                        let number = RichText::new(format!("{:>5} ", i + 1))
                            .monospace()
                            .color(if active { theme::ACCENT } else { theme::MUTED });
                        ui.add(Label::new(number).selectable(false).extend());
                        ui.add(Label::new(job).selectable(true).extend());
                    });
                });
            }
        });
    }
}
