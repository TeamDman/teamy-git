use super::source_view::source_job;
use super::theme;
use crate::operations::FilesPreviewReport;
use crate::window_ipc::LinkAction;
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
    report: FilesPreviewReport,
    reveal: bool,
    pub error: Option<String>,
}

impl ReferenceViewer {
    pub fn new(report: FilesPreviewReport) -> Self {
        Self {
            report,
            reveal: true,
            error: None,
        }
    }

    pub fn snapshot(&self) -> PreviewSnapshot {
        PreviewSnapshot {
            link: self.report.link,
            commit: self.report.commit.clone(),
            path: self.report.path.clone(),
            focus: self.report.focus,
            line_count: self.report.line_count,
        }
    }

    pub fn show(&mut self, ctx: &Context) -> Option<LinkAction> {
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(18.)
            .fill(theme::CANVAS);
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
                        self.code(ui);
                    });
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    let lines = self.report.line_count;
                    ui.label(theme::secondary(format!("{lines} lines   ·   Read only")));
                    if self.report.focus.is_some() && ui.button("Show cited lines").clicked() {
                        self.reveal = true;
                    }
                });
            });
        modal.should_close().then_some(LinkAction::Dismiss)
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
        let max_height = (ui.ctx().viewport_rect().height() - 210.).max(100.);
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
