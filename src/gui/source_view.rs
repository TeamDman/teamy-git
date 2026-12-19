use super::ReviewBody;
use super::SourceNavigator;
use super::theme;
use crate::document::SourceDiff;
use crate::domain::ByteRange;
use crate::domain::DiffLine;
use crate::domain::LineEnding;
use crate::domain::SyntaxKind;
use eframe::egui::Align;
use eframe::egui::Align2;
use eframe::egui::Color32;
use eframe::egui::FontId;
use eframe::egui::Frame;
use eframe::egui::Rect;
use eframe::egui::ScrollArea;
use eframe::egui::Sense;
use eframe::egui::Stroke;
use eframe::egui::TextBuffer;
use eframe::egui::TextEdit;
use eframe::egui::TextFormat;
use eframe::egui::Ui;
use eframe::egui::UiBuilder;
use eframe::egui::pos2;
use eframe::egui::text::CCursor;
use eframe::egui::text::LayoutJob;
use eframe::egui::text_edit::TextEditOutput;
use eframe::egui::vec2;
use teamy_git_symbols::identifier_part;
use teamy_git_symbols::symbol_at;

const FONT_SIZE: f32 = 15.;
const REMOVED_EDIT: Color32 = Color32::from_rgb(115, 47, 59);
const ADDED_EDIT: Color32 = Color32::from_rgb(25, 91, 65);
const REMOVED: Color32 = Color32::from_rgb(59, 33, 40);

impl ReviewBody<'_> {
    /// Allocate the scroll extent once, then lay out only the rows that can
    /// actually be seen. Fixed row heights keep both number columns aligned.
    #[expect(
        clippy::cast_precision_loss,
        reason = "Row indices and line widths map to screen coordinates only"
    )]
    pub(super) fn source(
        &mut self,
        ui: &mut Ui,
        diff: &SourceDiff,
        navigator: &mut SourceNavigator,
    ) {
        if diff.base_text_unavailable {
            ui.colored_label(
                theme::WARNING,
                "The base is binary or invalid UTF-8. Showing head text only.",
            );
        }
        if diff.lines.is_empty() {
            ui.label(theme::secondary("This file is empty."));
            return;
        }
        let font = FontId::monospace(FONT_SIZE);
        let (advance, height) = ui.fonts_mut(|fonts| {
            (
                fonts.glyph_width(&font, '0'),
                fonts.row_height(&font).ceil() + 4.,
            )
        });
        let digits = diff.lines.len().to_string().len().max(3);
        let column = (digits as f32 + 1.) * advance;
        let gutter = column * 2. + 32.;
        let width = ui
            .available_width()
            .max(gutter + advance * (diff.max_columns as f32 + 3.));
        let mut area = ScrollArea::both()
            .auto_shrink([false, false])
            .id_salt("source-rows");
        if let Some(id) = self.jump.take()
            && let Some(draft) = self.drafts.iter().find(|d| d.draft_id == id)
            && let Some(i) = diff.lines.iter().position(|line| {
                line.head_bytes
                    .is_some_and(|bytes| bytes.overlaps(&draft.byte_range))
            })
        {
            *navigator = SourceNavigator::at(Some(i), None, None);
        }
        let left = ui.next_widget_position().x;
        let available = vec2(
            (ui.available_width() - gutter).max(1.),
            ui.available_height(),
        );
        let jumping = navigator.revealing();
        if let Some(offset) = navigator.scroll_offset(height, available, |row, column| {
            self.word_position(ui, diff, row, column)
        }) {
            area = area.scroll_offset(offset);
        }
        ui.spacing_mut().item_spacing.y = 0.;
        let rendered = area.show_rows(ui, height, diff.lines.len(), |ui, visible| {
            ui.set_min_width(width);
            for i in visible {
                let line = &diff.lines[i];
                let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                // Rows move horizontally. Both sets of numbers stay fixed.
                let text_rect = Rect::from_min_max(rect.min + vec2(gutter, 2.), rect.max);
                let rect = Rect::from_min_max(pos2(left.max(rect.left()), rect.top()), rect.max);
                Self::gutter(ui, line, rect, column);
                if navigator.row == Some(i) {
                    ui.painter()
                        .rect_filled(rect, 0., theme::ACCENT.gamma_multiply(0.12));
                    ui.painter().line_segment(
                        [rect.left_top(), rect.left_bottom()],
                        Stroke::new(4., theme::ACCENT),
                    );
                }
                if text_rect.left() < rect.left() + gutter - 0.5 {
                    let edge = rect.left() + gutter - 4.;
                    ui.painter()
                        .vline(edge, rect.y_range(), Stroke::new(1., theme::OUTLINE));
                }
                let mut cell = ui.new_child(UiBuilder::new().id_salt(i).max_rect(text_rect));
                cell.shrink_clip_rect(Rect::from_min_max(rect.min + vec2(gutter, 0.), rect.max));
                let output = self.source_text(&mut cell, i, line);
                ui.expand_to_include_x(cell.min_rect().right());
                if jumping && output.response.has_focus() {
                    output.response.surrender_focus();
                }
                self.source_cursor(&cell, &output, navigator, i, line);
            }
        });
        navigator.offset = Some(rendered.state.offset);
    }

    fn word_position(&self, ui: &Ui, diff: &SourceDiff, row: usize, column: usize) -> (f32, f32) {
        let Some(line) = diff.lines.get(row) else {
            return (0., 0.);
        };
        let job = source_job(line, self.drafts.iter().map(|d| d.byte_range));
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
        let start = column - 1;
        let count = self
            .find
            .as_ref()
            .and_then(|bar| bar.hits.get(bar.current))
            .filter(|h| h.row == row && h.column == column)
            .and_then(|h| line.text.get(h.bytes.start..h.bytes.end))
            .map_or_else(
                || {
                    line.text
                        .chars()
                        .skip(start)
                        .take_while(|&c| identifier_part(c))
                        .count()
                },
                |text| text.chars().count(),
            );
        let x = |pos: usize| galley.pos_from_cursor(CCursor::new(pos)).left();
        (x(start), x(start + count))
    }

    fn source_cursor(
        &mut self,
        ui: &Ui,
        output: &TextEditOutput,
        navigator: &mut SourceNavigator,
        row: usize,
        line: &DiffLine,
    ) {
        let response = &output.response;
        if response.clicked() {
            navigator.row = Some(row);
            if line.head_line.is_some()
                && ui.input(|input| input.modifiers.command)
                && let Some(pos) = response.interact_pointer_pos()
            {
                let cursor = output.galley.cursor_from_pos(pos - output.galley_pos);
                navigator.definition_to_open = symbol_at(&line.text, cursor.index.0);
            }
        }
        if response.has_focus()
            && let Some(range) = output.cursor_range
        {
            let index = range.primary.index.0;
            navigator.row = Some(row);
            navigator.column = Some(index + 1);
            // Removed text supports copying, but must clear any prior head anchor.
            self.selection = Some(line.head_line.map_or((0, 0..0), |n| {
                let chars = range.as_sorted_char_range();
                (n - 1, chars.start.0..chars.end.0)
            }));
        } else if navigator.row == Some(row)
            && let Some(column) = navigator.column
        {
            let cursor = output.galley.pos_from_cursor(CCursor::new(column - 1));
            let at = cursor.translate(output.galley_pos.to_vec2());
            ui.painter().line_segment(
                [at.left_top(), at.left_bottom()],
                Stroke::new(2., theme::WARNING),
            );
        }
    }

    fn gutter(ui: &Ui, line: &DiffLine, rect: Rect, column: f32) {
        let (sign, accent, fill) = match (line.base_line, line.head_line) {
            (_, None) => ("−", theme::ERROR, REMOVED),
            (None, _) => ("+", theme::ADDED, theme::ADDED_FILL),
            _ => ("", theme::MUTED, Color32::TRANSPARENT),
        };
        let painter = ui.painter();
        if line.is_change() {
            painter.rect_filled(rect, 0., fill);
            painter.line_segment(
                [rect.left_top(), rect.left_bottom()],
                Stroke::new(3., accent),
            );
        }
        let y = rect.center().y;
        let x = rect.left() + 4.;
        let label = |at, text: String, color| {
            painter.text(
                pos2(at, y),
                Align2::RIGHT_CENTER,
                text,
                FontId::monospace(13.),
                color,
            )
        };
        if let Some(n) = line.base_line {
            label(x + column, n.to_string(), theme::MUTED);
        }
        if let Some(n) = line.head_line {
            label(x + 2. * column, n.to_string(), theme::MUTED);
        }
        label(x + 2. * column + 18., sign.into(), accent);
    }

    fn source_text(&self, ui: &mut Ui, row: usize, line: &DiffLine) -> TextEditOutput {
        let mut layout = |ui: &Ui, _: &dyn TextBuffer, _width: f32| {
            let mut job = source_job(line, self.drafts.iter().map(|d| d.byte_range));
            if let Some(find) = self.find.as_ref() {
                find.highlight(row, &mut job);
            }
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        let mut text = line.text.as_str();
        let output = TextEdit::singleline(&mut text)
            .id(ui.make_persistent_id("source-text"))
            .frame(Frame::NONE)
            .margin(0)
            .clip_text(false)
            .desired_width(f32::INFINITY)
            .vertical_align(Align::Center)
            .font(FontId::monospace(FONT_SIZE))
            .layouter(&mut layout)
            .show(ui);
        if line.ending == LineEnding::Missing
            || line
                .inline
                .as_ref()
                .is_some_and(|edits| edits.ending_changed)
        {
            let ending = match line.ending {
                LineEnding::Missing => "No newline",
                LineEnding::Crlf => "CRLF",
                LineEnding::Lf => "LF",
            };
            let at = output.galley_pos + vec2(output.galley.size().x + 10., 0.);
            let label = ui.painter().text(
                at,
                Align2::LEFT_TOP,
                ending,
                FontId::proportional(12.),
                theme::WARNING,
            );
            ui.expand_to_include_rect(label);
        }
        output
    }
}

fn color(kind: SyntaxKind) -> Color32 {
    match kind {
        SyntaxKind::Comment => Color32::from_rgb(159, 181, 190),
        SyntaxKind::Keyword => Color32::from_rgb(219, 173, 255),
        SyntaxKind::Type => Color32::from_rgb(107, 225, 210),
        SyntaxKind::Function | SyntaxKind::Heading => Color32::from_rgb(131, 197, 255),
        SyntaxKind::Attribute => Color32::from_rgb(255, 205, 133),
        SyntaxKind::Literal => Color32::from_rgb(199, 226, 148),
        SyntaxKind::Number => Color32::from_rgb(255, 175, 145),
        SyntaxKind::Field => Color32::from_rgb(175, 204, 250),
    }
}

/// Split runs at syntax and draft boundaries. Underlining leaves both
/// the glyph color and the text used by the editor's cursor unchanged.
fn source_job(line: &DiffLine, drafts: impl Iterator<Item = ByteRange>) -> LayoutJob {
    let content = line.text.as_str();
    let mut marks = Vec::new();
    if let Some(bytes) = line.head_bytes {
        for range in drafts.filter(|d| bytes.overlaps(d)) {
            let start = range.start.saturating_sub(bytes.start);
            let end = range.end.min(bytes.end) - bytes.start;
            if content.get(start..end).is_some() {
                marks.push(ByteRange { start, end });
            }
        }
    }
    let edits = line
        .inline
        .as_ref()
        .map_or(&[][..], |pair| pair.ranges.as_slice());
    let mut cuts = Vec::with_capacity(2 * (marks.len() + line.syntax.len() + edits.len()) + 1);
    for span in &line.syntax {
        cuts.extend([span.bytes.start, span.bytes.end]);
    }
    cuts.push(content.len());
    if !marks.is_empty() || !edits.is_empty() {
        for mark in marks.iter().chain(edits) {
            cuts.extend([mark.start, mark.end]);
        }
        cuts.sort_unstable();
    }
    let mut job = LayoutJob::default();
    let mut syntax = line.syntax.iter().peekable();
    let mut changes = edits.iter().peekable();
    let mut start = 0;
    for end in cuts {
        if end <= start && !content.is_empty() {
            continue;
        }
        while syntax.next_if(|s| s.bytes.end <= start).is_some() {}
        let tint = syntax
            .peek()
            .filter(|s| s.bytes.start <= start)
            .map_or(theme::TEXT, |s| color(s.kind));
        let mut format = TextFormat::simple(FontId::monospace(FONT_SIZE), tint);
        while changes.next_if(|edit| edit.end <= start).is_some() {}
        if changes
            .peek()
            .is_some_and(|edit| edit.start <= start && edit.len() != content.len())
        {
            format.background = if line.head_line.is_some() {
                ADDED_EDIT
            } else {
                REMOVED_EDIT
            };
        }
        if marks.iter().any(|m| m.overlaps(&ByteRange { start, end })) {
            format.underline = Stroke::new(2., theme::WARNING);
        }
        job.append(&content[start..end], 0., format);
        start = end;
    }
    job
}

#[test]
fn source_styles_and_drafts_preserve_displayed_bytes() {
    use crate::domain::LineEdits;
    use crate::domain::SyntaxSpan;
    let line = DiffLine {
        base_line: None,
        head_line: Some(2),
        head_bytes: Some(ByteRange { start: 20, end: 28 }),
        text: "let 🦀".into(),
        ending: LineEnding::Crlf,
        inline: Some(Box::new(LineEdits {
            counterpart_line: 3,
            ranges: vec![ByteRange { start: 0, end: 3 }],
            ending_changed: false,
        })),
        syntax: vec![SyntaxSpan {
            kind: SyntaxKind::Keyword,
            bytes: ByteRange { start: 0, end: 3 },
        }],
    };
    let job = source_job(
        &line,
        [
            ByteRange { start: 21, end: 27 },
            ByteRange { start: 22, end: 35 },
        ]
        .into_iter(),
    );
    assert_eq!(job.text, line.text);
    assert_eq!(job.sections[0].format.color, color(SyntaxKind::Keyword));
    assert_eq!(job.sections[0].format.underline, Stroke::NONE);
    assert_eq!(job.sections[0].format.background, ADDED_EDIT);
    assert_eq!(job.sections[1].format.background, ADDED_EDIT);
    assert_eq!(
        job.sections.last().unwrap().format.background,
        Color32::TRANSPARENT
    );
    let underlined: String = job
        .sections
        .iter()
        .filter(|s| !s.format.underline.is_empty())
        .map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0])
        .collect();
    assert_eq!(underlined, "t 🦀");
}
