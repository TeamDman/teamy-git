use super::ReviewWindowState;
use super::theme;
use crate::operations::DraftExportReport;
use crate::window_ipc::ExportAction as Action;
use crate::window_ipc::ExportSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;

#[derive(Debug)]
pub(super) struct ExportPreview {
    report: DraftExportReport,
    copy_requested: bool,
    pub error: Option<String>,
}

impl ExportPreview {
    pub fn new(report: DraftExportReport) -> Self {
        Self {
            report,
            copy_requested: false,
            error: None,
        }
    }

    pub fn is_current(&self, state: &ReviewWindowState) -> bool {
        !state.editor.dirty
            && self.report.session_revision == state.session.session_revision
            && self.report.session_id == state.session.session_id
    }

    pub fn can_copy(&self, quotes: bool, stale: bool) -> bool {
        self.report.exported_count > 0
            && self.report.include_quotes == quotes
            && self.report.include_stale == stale
    }

    /// Validation runs off the UI thread. Only send the exact preview to
    /// egui after a second read confirms that the Markdown is unchanged.
    pub fn copy_verified(&mut self, ctx: &Context, report: DraftExportReport) -> bool {
        if self.report != report || report.exported_count == 0 {
            return false;
        }
        ctx.copy_text(report.markdown);
        self.copy_requested = true;
        self.error = None;
        true
    }

    pub fn snapshot(&self) -> ExportSnapshot {
        ExportSnapshot {
            session_revision: self.report.session_revision,
            draft_count: self.report.draft_count,
            stale_count: self.report.stale_count,
            exported_count: self.report.exported_count,
            include_quotes: self.report.include_quotes,
            include_stale: self.report.include_stale,
            copy_requested: self.copy_requested,
        }
    }

    pub fn show(&self, ctx: &Context) -> Option<Action> {
        let palette = theme::palette_from_ctx(ctx);
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(20.)
            .fill(palette.canvas_color());
        let modal = theme::modal("export-drafts").frame(frame).show(ctx, |ui| {
            ui.set_width((ctx.viewport_rect().width() - 104.).min(790.));
            ui.horizontal(|ui| {
                ui.label(theme::title("Export review", 21.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(Button::new("Close   Esc").frame_when_inactive(false))
                        .clicked()
                    {
                        ui.close();
                    }
                    ui.label(theme::secondary(format!(
                        "Session revision {}",
                        self.report.session_revision
                    )));
                });
            });
            ui.add_space(6.);
            let action = self.options(ui);
            ui.add_space(4.);
            self.preview(ui);
            ui.add_space(6.);
            if let Some(message) = &self.error {
                ui.add(Label::new(RichText::new(message).color(palette.error_color())).truncate())
                    .on_hover_text(message);
            }
            action.or(self.footer(ui))
        });
        if modal.should_close() {
            Some(Action::Dismiss)
        } else {
            modal.inner
        }
    }

    fn options(&self, ui: &mut Ui) -> Option<Action> {
        let mut include_quotes = self.report.include_quotes;
        let mut include_stale = self.report.include_stale;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut include_quotes, "Include excerpts")
                .on_hover_text("Include the selected text with each comment.");
            let stale = self.report.stale_count;
            if stale != 0 || include_stale {
                ui.checkbox(
                    &mut include_stale,
                    format!("Include outdated drafts ({stale})"),
                )
                .on_hover_text("Keep comments with unverified locations in a separate section.");
            }
        });
        (self.report.include_quotes != include_quotes || self.report.include_stale != include_stale)
            .then_some(Action::Show {
                expected_session_revision: Some(self.report.session_revision),
                include_quotes,
                include_stale,
            })
    }

    fn preview(&self, ui: &mut Ui) {
        let palette = theme::palette(ui);
        let height = (ui.ctx().viewport_rect().height() - 253.).clamp(84., 558.);
        Frame::new()
            .inner_margin(14.)
            .corner_radius(6.)
            .fill(palette.sidebar_color())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ScrollArea::vertical()
                    .id_salt((
                        "export",
                        self.report.session_id.as_str(),
                        self.report.session_revision,
                    ))
                    .auto_shrink([false, true])
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.set_min_height(height.min(230.));
                        ui.add(
                            Label::new(
                                RichText::new(&self.report.markdown)
                                    .monospace()
                                    .color(palette.text_color()),
                            )
                            .wrap()
                            .selectable(true),
                        );
                    });
            });
    }

    fn footer(&self, ui: &mut Ui) -> Option<Action> {
        let enabled = self.report.exported_count > 0;
        let mut copy = ui.input_mut(|input| input.consume_key(Modifiers::CTRL, Key::Enter));
        ui.horizontal(|ui| {
            let included = self.report.exported_count;
            let total = self.report.draft_count;
            let noun = if total == 1 { "draft" } else { "drafts" };
            ui.vertical(|ui| {
                ui.label(theme::title(
                    if included == total {
                        format!("{included} saved {noun}")
                    } else {
                        format!("{included} of {total} {noun} included")
                    },
                    16.,
                ));
                ui.label(theme::secondary("Nothing will be posted."));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = if self.copy_requested {
                    "Copy again"
                } else {
                    "Copy Markdown"
                };
                copy |= theme::primary(ui, text, enabled)
                    .on_hover_text("Copy the complete review   Ctrl+Enter")
                    .on_disabled_hover_text("Include outdated drafts to copy them.")
                    .clicked();
                if self.copy_requested {
                    ui.colored_label(theme::palette(ui).accent_color(), "Sent to clipboard");
                } else {
                    ui.label(theme::secondary("Ctrl+Enter"));
                }
            });
        });
        (enabled && copy).then_some(Action::Copy {
            expected_session_revision: self.report.session_revision,
            include_quotes: self.report.include_quotes,
            include_stale: self.report.include_stale,
        })
    }
}

#[test]
fn copy_uses_exactly_the_open_nonempty_markdown_and_never_returns_its_text_in_snapshot() {
    use crate::domain::Revision;
    use crate::domain::SessionId;
    use crate::domain::StateProvenance;
    use eframe::egui::Event;
    use eframe::egui::OutputCommand;
    use eframe::egui::RawInput;

    let ctx = Context::default();
    theme::configure(&ctx);
    let report = DraftExportReport {
        session_id: SessionId::parse("docs").unwrap(),
        session_revision: Revision::INITIAL,
        provenance: StateProvenance::Saved,
        draft_count: 1,
        exported_count: 1,
        stale_count: 0,
        include_quotes: false,
        include_stale: false,
        markdown: "# Review\n\nLocal note\n".into(),
    };
    let mut preview = ExportPreview::new(report.clone());
    assert!(!preview.can_copy(true, false));
    assert!(!preview.can_copy(false, true));
    assert!(!preview.snapshot().copy_requested);
    assert!(!format!("{preview:?}").contains("Local note"));
    let mut requested = None;
    let mut input = RawInput::default();
    input.events.push(Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL,
    });
    let mut key_frame = ctx.run_ui(input, |_| {
        if let Some(action) = preview.show(&ctx) {
            requested = Some(action);
        }
    });
    key_frame.textures_delta.clear();
    assert_eq!(key_frame.platform_output.commands.len(), 0);
    assert_eq!(
        requested,
        Some(Action::Copy {
            expected_session_revision: Revision::INITIAL,
            include_quotes: false,
            include_stale: false,
        })
    );
    let mut out = ctx.run_ui(RawInput::default(), |_| {
        let mut changed = report.clone();
        changed.markdown.push_str("Other");
        assert!(!preview.copy_verified(&ctx, changed));
        let mut empty = report.clone();
        empty.exported_count = 0;
        assert!(!ExportPreview::new(empty.clone()).copy_verified(&ctx, empty));
        assert!(preview.copy_verified(&ctx, report.clone()));
    });
    out.textures_delta.clear();
    assert!(
        matches!(out.platform_output.commands.as_slice(), [OutputCommand::CopyText(text)] if *text == report.markdown)
    );
    assert!(preview.snapshot().copy_requested);
}
