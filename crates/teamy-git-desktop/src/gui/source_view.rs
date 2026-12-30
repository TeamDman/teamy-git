use super::ReviewBody;
use super::SourceNavigator;
use super::content_zoom;
use super::display_row::DisplayRow;
use super::reader_selection::ReaderSelection;
use super::source_grid::SourceGrid;
use super::source_rows::SourceRows;
use super::theme;
use crate::document::SourceDiff;
use crate::domain::ByteRange;
use crate::domain::DiffLayout;
use crate::domain::DiffLine;
use crate::domain::DiffSide;
use crate::domain::LineEnding;
use crate::domain::SyntaxKind;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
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

impl ReviewBody<'_> {
    /// Virtualize by display row and keep each text editor keyed to the
    /// immutable source line, even when a gap changes the visible indices.
    pub(super) fn source(
        &mut self,
        ui: &mut Ui,
        diff: &SourceDiff,
        navigator: &mut SourceNavigator,
        rows: &mut SourceRows,
        markdown: bool,
    ) {
        let palette = theme::palette(ui);
        if diff.base_text_unavailable {
            ui.colored_label(
                palette.warning_color(),
                "The base is binary or invalid UTF-8. Showing head text only.",
            );
        }
        if diff.lines.is_empty() {
            ui.label(theme::secondary("This file is empty."));
            return;
        }
        content_zoom::register(ui);
        let layout = rows.settings.layout;
        let wrap = rows.settings.wrap.enabled(markdown);
        let font_size = content_zoom::size(ui, wrap && rows.len() > 4096);
        let grid = SourceGrid::new(
            ui,
            diff,
            layout,
            &FontId::monospace(font_size),
            navigator.revealing(),
            wrap,
        );
        ui.spacing_mut().item_spacing.y = 0.;
        if layout == DiffLayout::Split {
            grid.header(
                ui,
                rows.line_counts,
                if self.reference {
                    ["Left", "Right"]
                } else {
                    ["Base", "Head"]
                },
            );
        }
        if grid.wrap {
            self.wrapped_source(ui, grid, diff, navigator, rows);
            return;
        }
        let mut area = ScrollArea::both()
            .auto_shrink([false, false])
            .id_salt("source-rows")
            .animated(false);
        let available = vec2((grid.pane - grid.gutter).max(1.), ui.available_height());
        if let Some(offset) =
            navigator.scroll_offset(rows, grid.height, available, |row, column| {
                self.word_position(ui, diff, row, column)
            })
        {
            area = area.scroll_offset(offset);
        }
        let mut expand = None;
        let rendered = area.show_rows(ui, grid.height, rows.len(), |ui, visible| {
            ui.set_min_width(grid.width);
            for pos in visible {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(grid.width, grid.height), Sense::hover());
                if let Some(start) =
                    self.paint_source_row(ui, grid, (rect, rows.row(pos)), diff, navigator)
                {
                    expand = Some(start);
                }
            }
        });
        navigator.offset = Some(rendered.state.offset);
        if let Some(start) = expand {
            rows.expand_at(start);
            ui.ctx().request_discard("reveal unchanged context");
        }
    }

    pub(super) fn paint_source_row(
        &mut self,
        ui: &mut Ui,
        grid: SourceGrid,
        (rect, row): (Rect, DisplayRow),
        diff: &SourceDiff,
        navigator: &mut SourceNavigator,
    ) -> Option<usize> {
        let palette = theme::palette(ui);
        match row {
            DisplayRow::Gap { start, end } => {
                if grid.gap(
                    ui,
                    rect,
                    diff,
                    start,
                    end,
                    if self.reference { "Right" } else { "Head" },
                ) {
                    return Some(start);
                }
            }
            DisplayRow::Unified(i) => {
                self.draw_cell(ui, grid, rect, navigator, (i, &diff.lines[i]), None);
            }
            DisplayRow::Split(pair) => {
                for (side, index) in [
                    (DiffSide::Base, pair.base_index),
                    (DiffSide::Head, pair.head_index),
                ] {
                    if let Some(i) = index {
                        self.draw_cell(ui, grid, rect, navigator, (i, &diff.lines[i]), Some(side));
                    } else {
                        let (clip, _) = grid.bounds(rect, Some(side));
                        ui.painter().rect_filled(clip, 0., palette.sidebar_color());
                    }
                }
                ui.painter().vline(
                    grid.left + grid.pane,
                    rect.y_range(),
                    Stroke::new(1., palette.outline_color()),
                );
            }
        }

        None
    }

    fn draw_cell(
        &mut self,
        ui: &mut Ui,
        grid: SourceGrid,
        slot: Rect,
        navigator: &mut SourceNavigator,
        (i, line): (usize, &DiffLine),
        side: Option<DiffSide>,
    ) {
        let palette = theme::palette(ui);
        let (rect, text_rect) = grid.bounds(slot, side);
        Self::gutter(ui, line, rect, grid, side, &palette);
        let current = navigator.row == Some(i)
            && (side.is_none()
                || line.is_change()
                || side == Some(navigator.side.unwrap_or(DiffSide::Head)));
        if current {
            let accent = palette.accent_color();
            ui.painter()
                .rect_filled(rect, 0., accent.gamma_multiply(0.12));
            ui.painter().line_segment(
                [rect.left_top(), rect.left_bottom()],
                Stroke::new(4., accent),
            );
        }
        if text_rect.left() < rect.left() + grid.gutter - 0.5 {
            ui.painter().vline(
                rect.left() + grid.gutter - 4.,
                rect.y_range(),
                Stroke::new(1., palette.outline_color()),
            );
        }
        let mut cell = ui.new_child(UiBuilder::new().id_salt((i, side)).max_rect(text_rect));
        cell.shrink_clip_rect(Rect::from_min_max(
            rect.min + vec2(grid.gutter, 0.),
            rect.max - vec2(if side == Some(DiffSide::Base) { 6. } else { 0. }, 0.),
        ));
        let output = self.source_text(&mut cell, i, line, side, grid, &palette);
        if output.response.has_focus() {
            super::keybinding::observe_read_only(ui, output.response.id);
        }
        let extra = if side == Some(DiffSide::Base) {
            grid.pane
        } else {
            0.
        };
        if !grid.wrap {
            ui.expand_to_include_x(cell.min_rect().right() + extra);
        } else if current {
            let character = navigator.column.unwrap_or(1) - 1;
            let rect = output
                .galley
                .pos_from_cursor(CCursor::new(character))
                .translate(output.galley_pos.to_vec2());
            navigator.wrapped_target_visible = cell.clip_rect().intersects(rect.expand(0.5));
        }
        if grid.jumping && output.response.has_focus() {
            output.response.surrender_focus();
        }
        self.source_cursor(
            &cell,
            &output,
            navigator,
            (i, line),
            side,
            current,
            &palette,
        );
    }

    fn word_position(&self, ui: &Ui, diff: &SourceDiff, row: usize, column: usize) -> (f32, f32) {
        let Some(line) = diff.lines.get(row) else {
            return (0., 0.);
        };
        let palette = theme::palette(ui);
        let job = source_job(
            line,
            self.drafts.iter().map(|d| (d.side, d.byte_range)),
            &palette,
            content_zoom::size(ui, false),
        );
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

    #[expect(
        clippy::too_many_arguments,
        reason = "Explicit render cell parameters without an artificial parameter bag"
    )]
    fn source_cursor(
        &mut self,
        ui: &Ui,
        output: &TextEditOutput,
        navigator: &mut SourceNavigator,
        (row, line): (usize, &DiffLine),
        side: Option<DiffSide>,
        current: bool,
        palette: &ShellThemePalette,
    ) {
        let response = &output.response;
        let selected = side.unwrap_or(if line.head_line.is_some() {
            DiffSide::Head
        } else {
            DiffSide::Base
        });
        if response.clicked() {
            navigator.row = Some(row);
            navigator.side = side;
            if !self.reference
                && ui.input(|input| input.modifiers.command)
                && let Some(pos) = response.interact_pointer_pos()
            {
                let cursor = output.galley.cursor_from_pos(pos - output.galley_pos);
                navigator.column = Some(cursor.index.0 + 1);
                navigator.definition_to_open =
                    symbol_at(&line.text, cursor.index.0).map(|symbol| (selected, symbol));
            }
        }
        if response.has_focus()
            && let Some(range) = output.cursor_range
        {
            let index = range.primary.index.0;
            navigator.row = Some(row);
            navigator.side = side;
            navigator.column = Some(index + 1);

            let chars = range.as_sorted_char_range();
            let bytes = line.selection(selected, chars.start.0..chars.end.0);
            self.selection = Some(ReaderSelection::Source(selected, bytes));
        } else if current && let Some(column) = navigator.column {
            let cursor = output.galley.pos_from_cursor(CCursor::new(column - 1));
            let at = cursor.translate(output.galley_pos.to_vec2());
            ui.painter().line_segment(
                [at.left_top(), at.left_bottom()],
                Stroke::new(2., palette.warning_color()),
            );
        }
    }

    fn gutter(
        ui: &Ui,
        line: &DiffLine,
        rect: Rect,
        grid: SourceGrid,
        side: Option<DiffSide>,
        palette: &ShellThemePalette,
    ) {
        let column = grid.column;
        let muted = palette.muted_color();
        let (sign, accent, fill) = match (line.base_line, line.head_line) {
            (_, None) => ("−", palette.removed_color(), palette.removed_fill_color()),
            (None, _) => ("+", palette.added_color(), palette.added_fill_color()),
            _ => ("", muted, Color32::TRANSPARENT),
        };
        let painter = ui.painter();
        if line.is_change() {
            painter.rect_filled(rect, 0., fill);
            painter.line_segment(
                [rect.left_top(), rect.left_bottom()],
                Stroke::new(3., accent),
            );
        }
        let y = rect.top() + grid.height * 0.5;
        let x = rect.left() + 4.;
        let label = |at, text: String, color| {
            painter.text(
                pos2(at, y),
                Align2::RIGHT_CENTER,
                text,
                FontId::monospace((grid.font_size - 2.).max(8.)),
                color,
            )
        };
        if let Some(side) = side {
            let n = match side {
                DiffSide::Base => line.base_line,
                DiffSide::Head => line.head_line,
            };
            if let Some(n) = n {
                label(x + column - 3., n.to_string(), muted);
            }
            label(x + column + 13., sign.into(), accent);
            return;
        }
        if let Some(n) = line.base_line {
            label(x + column, n.to_string(), muted);
        }
        if let Some(n) = line.head_line {
            label(x + 2. * column, n.to_string(), muted);
        }
        label(x + 2. * column + 18., sign.into(), accent);
    }

    fn source_text(
        &self,
        ui: &mut Ui,
        row: usize,
        line: &DiffLine,
        side: Option<DiffSide>,
        grid: SourceGrid,
        palette: &ShellThemePalette,
    ) -> TextEditOutput {
        let palette_copy = *palette;
        let mut layout = |ui: &Ui, _: &dyn TextBuffer, _width: f32| {
            let mut job = source_job(
                line,
                self.drafts
                    .iter()
                    .filter(|d| side.is_none_or(|s| s == d.side))
                    .map(|d| (d.side, d.byte_range)),
                &palette_copy,
                grid.font_size,
            );
            if grid.wrap {
                job.wrap.max_width = grid.wrap_width();
            }
            if let Some(find) = self.find.as_ref() {
                find.highlight(row, &mut job, &palette_copy);
            }
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        let mut text = line.text.as_str();
        let edit = if grid.wrap {
            TextEdit::multiline(&mut text).desired_rows(1)
        } else {
            TextEdit::singleline(&mut text)
        };
        let output = edit
            .id(ui.make_persistent_id("source-text"))
            .frame(Frame::NONE)
            .margin(0)
            .clip_text(false)
            .desired_width(f32::INFINITY)
            .vertical_align(if grid.wrap { Align::Min } else { Align::Center })
            .font(FontId::monospace(grid.font_size))
            .layouter(&mut layout)
            .show(ui);
        if show_ending(line) {
            let ending = match line.ending {
                LineEnding::Missing => "No newline",
                LineEnding::Crlf => "CRLF",
                LineEnding::Lf => "LF",
            };
            let at = output.galley_pos
                + if grid.wrap {
                    vec2(0., output.galley.size().y)
                } else {
                    vec2(output.galley.size().x + 10., 0.)
                };
            let label = ui.painter().text(
                at,
                Align2::LEFT_TOP,
                ending,
                FontId::proportional(12.),
                palette.warning_color(),
            );
            ui.expand_to_include_rect(label);
        }
        output
    }
}

pub(super) fn show_ending(line: &DiffLine) -> bool {
    line.ending == LineEnding::Missing
        || line
            .inline
            .as_ref()
            .is_some_and(|edits| edits.ending_changed)
}

pub(super) fn syntax_color(palette: &ShellThemePalette, kind: SyntaxKind) -> Color32 {
    match kind {
        SyntaxKind::Comment => palette.syntax_comment.to_color32(),
        SyntaxKind::Keyword => palette.syntax_keyword.to_color32(),
        SyntaxKind::Type => palette.syntax_type.to_color32(),
        SyntaxKind::Function => palette.syntax_function.to_color32(),
        SyntaxKind::Heading => palette.syntax_heading.to_color32(),
        SyntaxKind::Attribute => palette.syntax_attribute.to_color32(),
        SyntaxKind::Literal => palette.syntax_literal.to_color32(),
        SyntaxKind::Number => palette.syntax_number.to_color32(),
        SyntaxKind::Field => palette.syntax_field.to_color32(),
        SyntaxKind::Template => palette.syntax_template.to_color32(),
        SyntaxKind::TemplateArgument => palette.syntax_template_argument.to_color32(),
    }
}

/// Split runs at syntax and draft boundaries. Underlining leaves both
/// the glyph color and the text used by the editor's cursor unchanged.
pub(super) fn source_job(
    line: &DiffLine,
    drafts: impl Iterator<Item = (DiffSide, ByteRange)>,
    palette: &ShellThemePalette,
    font_size: f32,
) -> LayoutJob {
    let content = line.text.as_str();
    let mut marks = Vec::new();
    for (side, range) in drafts {
        if let Some(bytes) = line.bytes(side).filter(|bytes| bytes.overlaps(&range)) {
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
            .map_or_else(|| palette.text_color(), |s| syntax_color(palette, s.kind));
        let mut format = TextFormat::simple(FontId::monospace(font_size), tint);
        while changes.next_if(|edit| edit.end <= start).is_some() {}
        if changes
            .peek()
            .is_some_and(|edit| edit.start <= start && edit.len() != content.len())
        {
            format.background = if line.head_line.is_some() {
                palette.added_edit_color()
            } else {
                palette.removed_edit_color()
            };
        }
        if marks.iter().any(|m| m.overlaps(&ByteRange { start, end })) {
            format.underline = Stroke::new(2., palette.warning_color());
        }
        job.append(&content[start..end], 0., format);
        start = end;
    }
    job
}

#[test]
fn source_styles_and_drafts_preserve_displayed_bytes_across_light_and_dark_themes() {
    use crate::domain::LineEdits;
    use crate::domain::SyntaxSpan;
    let line = DiffLine {
        base_line: None,
        head_line: Some(2),
        base_bytes: None,
        head_bytes: Some(ByteRange { start: 20, end: 28 }),
        text: "let 🦀".into(),
        ending: LineEnding::Crlf,
        base_ending: None,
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
    for palette in [
        ShellThemePalette::teamy_slate(),
        ShellThemePalette::azure_light(),
    ] {
        let job = source_job(
            &line,
            [
                (DiffSide::Base, ByteRange { start: 20, end: 28 }),
                (DiffSide::Head, ByteRange { start: 21, end: 27 }),
                (DiffSide::Head, ByteRange { start: 22, end: 35 }),
            ]
            .into_iter(),
            &palette,
            15.,
        );
        assert_eq!(job.text, line.text);
        assert_eq!(
            job.sections[0].format.color,
            syntax_color(&palette, SyntaxKind::Keyword)
        );
        assert_eq!(job.sections[0].format.underline, Stroke::NONE);
        assert_eq!(
            job.sections[0].format.background,
            palette.added_edit_color()
        );
        assert_eq!(
            job.sections[1].format.background,
            palette.added_edit_color()
        );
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
    let light = ShellThemePalette::azure_light();
    let dark = ShellThemePalette::teamy_slate();
    assert_ne!(
        syntax_color(&light, SyntaxKind::Keyword),
        syntax_color(&dark, SyntaxKind::Keyword)
    );
}
