use super::FindBar;
use super::MarkdownClick;
use super::MarkdownPosition;
use super::PaneDivider;
use super::ReviewWindowState;
use super::SourceNavigator;
use super::markdown_panes;
use super::markdown_target::MarkdownTarget;
use super::reader_selection::ReaderSelection;
use super::source_rows::SourceRows;
use super::theme;
use crate::document::DocumentBlock;
use crate::document::DocumentBlockKind as Kind;
use crate::document::DocumentContentState;
use crate::document::DocumentNavigation;
use crate::document::LinkTarget;
use crate::document::ReviewDocument;
use crate::document::SourceDiff;
use crate::document::TextStyle;
use crate::domain::AnchorResolutionError;
use crate::domain::BaseDeletionIndicator;
use crate::domain::ByteRange;
use crate::domain::DiffSide;
use crate::domain::DraftStaleness;
use crate::domain::RenderMode;
use crate::operations::DraftSummary;
use crate::operations::ViewShowReport;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use eframe::egui::Align;
use eframe::egui::Color32;
use eframe::egui::FontId;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Stroke;
use eframe::egui::TextEdit;
use eframe::egui::TextFormat;
use eframe::egui::Ui;
use eframe::egui::text::CCursor;
use eframe::egui::text::LayoutJob;
use eframe::egui::text_edit::TextEditOutput;
use eframe::egui::{self};
use teamy_git_review::content_zoom::DEFAULT_FONT_SIZE;

#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent render-pass flags for read-only, seek, deletion and changes-only state"
)]
pub(super) struct ReviewBody<'a> {
    pub(super) drafts: Vec<&'a DraftSummary>,
    reveal: Option<egui::Rect>,
    navigation: &'a DocumentNavigation,
    pub(super) reference: bool,
    target: Option<MarkdownTarget>,
    seek_source: bool,
    source_match: Option<ByteRange>,
    deletion: Option<usize>,
    deletion_visible: bool,
    click: Option<MarkdownClick>,
    pub(super) find: Option<&'a mut FindBar>,
    pub(super) selection: Option<ReaderSelection>,
    changes_only: bool,
    text_scale: f32,
}

impl ReviewBody<'_> {
    pub fn show(ui: &mut Ui, state: &mut ReviewWindowState) -> Option<MarkdownClick> {
        let Some(doc) = &state.document else {
            Self::empty_state(ui, state);
            return None;
        };
        if let Some(file) = state.current_file() {
            Self::details(ui, file, &doc.state, doc.source_diff.is_some());
        }
        let mut body = ReviewBody {
            drafts: state
                .session
                .drafts
                .iter()
                .filter(|d| d.path == doc.path && d.staleness == DraftStaleness::Fresh)
                .collect(),
            find: state.find_bar.as_mut(),
            reveal: None,
            navigation: &doc.navigation,
            reference: false,
            changes_only: state.view.diff.context == Some(0),
            text_scale: 1.,
            target: None,
            seek_source: false,
            source_match: None,
            click: None,
            deletion: None,
            deletion_visible: false,
            selection: None,
        };
        if doc.render_mode == RenderMode::SplitMarkdown
            && matches!(doc.state, DocumentContentState::Anchorable { .. })
        {
            body.both(
                ui,
                doc,
                &mut state.navigator,
                &mut state.source_rows,
                &mut state.markdown_position,
                &state.view,
            );
        } else if let Some(diff) = &doc.source_diff {
            if doc.blob_id.is_none() {
                ui.label(theme::secondary(
                    if doc.blob_for(DiffSide::Base).is_some() {
                        "Deleted file   ·   Select original text to comment on the base."
                    } else {
                        "Deleted file   ·   Read only"
                    },
                ));
            }
            ui.push_id(("source", &doc.path, &doc.blob_id), |ui| {
                body.source(
                    ui,
                    diff,
                    &mut state.navigator,
                    &mut state.source_rows,
                    doc.path.is_markdown(),
                );
            });
        } else {
            body.page(ui, doc, &mut state.markdown_position);
        }
        if let Some(selection) = body.selection {
            state.active_selection = None;
            state.selection_error = None;
            match selection.resolve(doc, &state.session) {
                Ok(anchor) => state.active_selection = anchor,
                Err(AnchorResolutionError::AmbiguousSourceMapping { reason, .. }) => {
                    state.selection_error = Some(format!("Ambiguous source mapping. {reason}"));
                }
                Err(e) => state.selection_error = Some(e.to_string()),
            }
        }
        body.click
    }

    fn both(
        &mut self,
        ui: &mut Ui,
        doc: &ReviewDocument,
        navigator: &mut SourceNavigator,
        rows: &mut SourceRows,
        position: &mut MarkdownPosition,
        view: &ViewShowReport,
    ) {
        let Some(diff) = &doc.source_diff else {
            self.page(ui, doc, position);
            return;
        };
        let key = ui
            .id()
            .with((&view.session_id, &view.view_id, view.view_revision));
        let ([mut source, mut preview], resize) =
            markdown_panes::split(ui, key, PaneDivider::Source.ratio(view.split_ratios));
        if let Some(percent) = resize {
            self.click = Some(MarkdownClick::Resize(percent));
        }
        let before = (navigator.row, navigator.column);
        source.push_id((&doc.path, &doc.blob_id), |ui| {
            self.source(ui, diff, navigator, rows, true);
        });
        // A find hit is relative to a source line. The preview may have
        // fewer characters, multiple cells per line, or no visible text.
        self.source_match = self
            .find
            .take()
            .and_then(|bar| bar.hits.get(bar.current))
            .and_then(|hit| {
                let start = diff.lines.get(hit.row)?.head_bytes?.start;
                Some(ByteRange {
                    start: start + hit.bytes.start,
                    end: start + hit.bytes.end,
                })
            });
        if before != (navigator.row, navigator.column) {
            position.follow_cursor(navigator, diff);
        }
        self.page(&mut preview, doc, position);
    }

    pub(super) fn reference(ui: &mut Ui, doc: &ReviewDocument, position: &mut MarkdownPosition) {
        Self::read_only(&doc.navigation).page(ui, doc, position);
    }

    pub(super) fn variants(
        ui: &mut Ui,
        diff: &SourceDiff,
        cursor: &mut SourceNavigator,
        rows: &mut SourceRows,
        markdown: bool,
    ) {
        Self::read_only(&DocumentNavigation::default()).source(ui, diff, cursor, rows, markdown);
    }

    fn read_only(navigation: &DocumentNavigation) -> ReviewBody<'_> {
        ReviewBody {
            drafts: vec![],
            find: None,
            reveal: None,
            navigation,
            reference: true,
            changes_only: false,
            text_scale: 1.,
            target: None,
            seek_source: false,
            source_match: None,
            click: None,
            deletion: None,
            deletion_visible: false,
            selection: None,
        }
    }

    fn page(&mut self, ui: &mut Ui, doc: &ReviewDocument, position: &mut MarkdownPosition) {
        let (blocks, trailing, added, source_len) = match &doc.state {
            DocumentContentState::NonAnchorable { .. } => return,
            DocumentContentState::Anchorable {
                blocks,
                trailing_deletions,
                added_byte_ranges,
                source,
            } => (blocks, trailing_deletions, added_byte_ranges, source.len()),
        };
        super::content_zoom::register(ui);
        self.text_scale =
            super::content_zoom::size(ui, blocks.len() > 1500) / f32::from(DEFAULT_FONT_SIZE);
        position.scale_to(self.text_scale);
        let seek = position.prepare(blocks, &doc.navigation, ui.available_size());
        self.target = position.target;
        self.deletion = position.deletion;
        self.seek_source = seek && (position.source.is_some() || position.deletion.is_some());
        let source = doc.render_mode == RenderMode::PlainSource;
        let changes_only = self.changes_only && !source;
        let visible = changes_only.then(|| self.visible_blocks(blocks, source_len, added));
        let mut scroll = ScrollArea::vertical()
            .animated(false)
            .auto_shrink([false, false])
            .id_salt(("reader", &doc.path, &doc.blob_id, source, changes_only));
        if position.restore {
            scroll = scroll.vertical_scroll_offset(position.offset);
            position.restore = false;
        }
        let output = scroll.show(ui, |ui| {
            let mut i = 0;
            while i < blocks.len() {
                if let Some(visible) = &visible
                    && !visible[i]
                {
                    let count = visible[i..].iter().take_while(|&&show| !show).count();
                    ui.label(
                        theme::secondary(format!(
                            "⋯ {count} unchanged Markdown block{} hidden",
                            if count == 1 { "" } else { "s" }
                        ))
                        .size(12.),
                    );
                    i += count;
                    continue;
                }
                let block = &blocks[i];
                let used = ui
                    .push_id((&doc.blob_id, source, i), |ui| {
                        if let Kind::TableCell { columns, .. } = block.kind {
                            self.table(ui, &blocks[i..], i, columns)
                        } else {
                            self.deletions(ui, &block.deletions_before);
                            let output = self.passage(ui, i, block);
                            if seek
                                && !self.seek_source
                                && self.target.is_some_and(|t| t.block == i)
                            {
                                ui.scroll_to_rect(
                                    output.response.rect.expand(5.),
                                    Some(Align::Min),
                                );
                                ui.ctx()
                                    .request_discard("reveal the requested heading before capture");
                            }
                            self.observe(ui, i, block, &output);
                            1
                        }
                    })
                    .inner;
                i += used;
                if !source {
                    ui.add_space(10.);
                }
            }
            self.deletions(ui, trailing);
            // A nested horizontal table consumes both scroll axes.
            // Submit the vertical target to the document once outside it.
            if let Some(rect) = self.reveal {
                ui.scroll_to_rect(rect, Some(Align::Center));
                ui.ctx()
                    .request_discard("reveal the Markdown target before capture");
            }
        });
        position.offset = output.state.offset.y;
        position.target = self.target;
        position.deletion_visible = self.deletion_visible;
    }

    fn visible_blocks(
        &self,
        blocks: &[DocumentBlock],
        source_len: usize,
        added: &[ByteRange],
    ) -> Vec<bool> {
        let target = self.target.map(|t| t.block);
        let find = self
            .find
            .as_ref()
            .and_then(|bar| bar.hits.get(bar.current))
            .map(|hit| hit.row);
        let draft_ranges: Vec<_> = self
            .drafts
            .iter()
            .filter(|d| d.side == DiffSide::Head)
            .map(|d| d.byte_range)
            .collect();
        let source_hit = self
            .source_match
            .and_then(|range| MarkdownTarget::at_byte(blocks, range.start))
            .map(|target| target.block);
        visible_markdown_blocks(
            blocks,
            source_len,
            added,
            &[target, find, source_hit],
            &draft_ranges,
        )
    }

    fn empty_state(ui: &mut Ui, state: &ReviewWindowState) {
        let (heading, detail) = if state.files.is_empty() {
            (
                "No changes to review",
                "Choose another comparison from Reviews.",
            )
        } else if state.view.selected_file.is_some() {
            (
                "File no longer in comparison",
                "Use Find a changed file to choose another file.",
            )
        } else {
            (
                "No open files",
                "Choose a changed file from the explorer. Your drafts are still available.",
            )
        };
        ui.add_space(16.);
        ui.label(theme::title(heading, 22.));
        ui.label(theme::secondary(detail));
    }
    fn observe(&mut self, ui: &Ui, index: usize, block: &DocumentBlock, output: &TextEditOutput) {
        if output.response.has_focus() {
            super::keybinding::observe_read_only(ui, output.response.id);
        }
        if let Some(target) = &mut self.target
            && target.block == index
        {
            let cursor = output
                .galley
                .pos_from_cursor(CCursor::new(target.character));
            let rect = cursor.translate(output.galley_pos.to_vec2());
            target.visible = ui.clip_rect().intersects(rect.expand(0.5));
            if self.seek_source {
                self.reveal = Some(rect);
            }
        }
        if self.seek_source && output.response.has_focus() {
            output.response.surrender_focus();
        }
        if let Some(bar) = self.find.as_deref_mut()
            && bar.scroll_to == Some(index)
            && let Some(hit) = bar.hits.get(bar.current).filter(|h| h.row == index)
        {
            let cursor = output.galley.pos_from_cursor(CCursor::new(hit.column - 1));
            self.reveal = Some(cursor.translate(output.galley_pos.to_vec2()));
            bar.scroll_to = None;
        }
        if matches!(block.kind, Kind::TableCell { .. })
            && let Some(rect) = self.reveal.filter(|r| output.response.rect.intersects(*r))
        {
            ui.scroll_to_rect(rect, Some(Align::Center));
        }
        self.observe_link(ui, index, output);
        if output.response.has_focus()
            && let Some(range) = output.cursor_range
        {
            let chars = range.as_sorted_char_range();
            self.selection = Some(ReaderSelection::Passage {
                block: index,
                chars: chars.start.0..chars.end.0,
            });
        }
    }

    fn observe_link(&mut self, ui: &Ui, index: usize, output: &TextEditOutput) {
        let response = &output.response;
        if self.navigation.links.is_empty() || !response.hovered() {
            return;
        }
        let Some(pos) = response.hover_pos() else {
            return;
        };
        let relative = (pos - output.galley_pos).to_pos2();
        let Some(character) = Self::character_at(&output.galley, relative) else {
            return;
        };
        let Some(link) = self.navigation.link_at(index, character) else {
            return;
        };
        if self.reference {
            let destination = link.destination.chars().take(280).collect::<String>();
            response.response.clone().on_hover_text(destination);
            return;
        }
        let command = ui.input(|i| i.modifiers.command);
        if command {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if response.clicked() {
                self.click = Some(MarkdownClick::Link(link.number));
            }
        }
        let hint = match link.target {
            LinkTarget::External | LinkTarget::Unsupported => "Ctrl+click to inspect address",
            _ => "Ctrl+click to follow locally",
        };
        let destination = link.destination.chars().take(280).collect::<String>();
        response
            .response
            .clone()
            .on_hover_text(format!("{hint}\n{destination}"));
    }

    /// An insertion cursor rounds by half a glyph, which can activate the
    /// adjacent link. Only a character directly under the pointer is a hit.
    fn character_at(galley: &egui::Galley, pos: egui::Pos2) -> Option<usize> {
        let mut start = 0;
        for row in &galley.rows {
            if row.rect().contains(pos) {
                let x = pos.x - row.pos.x;
                return row
                    .glyphs
                    .iter()
                    .position(|g| g.pos.x <= x && x < g.max_x())
                    .map(|i| start + i);
            }
            start += row.glyphs.len() + usize::from(row.ends_with_newline);
        }
        None
    }

    /// Keep columns aligned across the whole table. A short label column needs
    /// less space than prose, while every column still needs room for a word.
    #[expect(
        clippy::cast_precision_loss,
        reason = "Cell lengths determine only relative pixel widths"
    )]
    fn table(
        &mut self,
        ui: &mut Ui,
        blocks: &[DocumentBlock],
        start: usize,
        columns: usize,
    ) -> usize {
        let columns = columns.max(1).min(blocks.len());
        let mut weights = vec![1_f32; columns];
        let count = table_span(blocks, columns);
        for row in blocks[..count].chunks(columns) {
            for (weight, cell) in weights.iter_mut().zip(row) {
                *weight = weight.max((cell.char_mappings.len() as f32).sqrt());
            }
        }
        if count == 0 {
            return 1;
        }
        let total = weights.iter().sum::<f32>();
        let n = columns as f32;
        let gap = 18.;
        let inner = (ui.available_width() - 28. - gap * (n - 1.)).max(n * 100.);
        let minimum = (inner / n * 0.4).max(85.);
        let remaining = inner - minimum * n;
        let widths: Vec<_> = weights
            .iter()
            .map(|w| minimum + remaining * w / total)
            .collect();
        let palette = theme::palette(ui);
        ScrollArea::horizontal()
            .animated(false)
            .id_salt(("table", start))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                for (r, row) in blocks[..count].chunks(columns).enumerate() {
                    for cell in row {
                        self.deletions(ui, &cell.deletions_before);
                    }
                    let has_changes = row.iter().any(DocumentBlock::has_added_chars);
                    let indices = start + r * columns..start + (r + 1) * columns;
                    let selected = self.target.is_some_and(|t| indices.contains(&t.block));
                    let result = Frame::new()
                        .fill(if selected {
                            palette.selected_color()
                        } else if r == 0 {
                            palette.hover_color()
                        } else {
                            palette.surface_color()
                        })
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.horizontal_top(|ui| {
                                for (c, (block, width)) in row.iter().zip(&widths).enumerate() {
                                    ui.vertical(|ui| {
                                        ui.set_width(*width);
                                        let index = start + r * columns + c;
                                        let output = self.block(ui, index, block, &palette);
                                        self.observe(ui, index, block, &output);
                                    });
                                }
                            });
                        });
                    if has_changes {
                        Self::addition_marker(ui, result.response.rect, &palette);
                    }
                }
            });
        count
    }

    fn addition_marker(ui: &Ui, rect: egui::Rect, palette: &ShellThemePalette) {
        ui.painter().line_segment(
            [rect.left_top(), rect.left_bottom()],
            Stroke::new(3., palette.added_color()),
        );
    }

    fn passage(&self, ui: &mut Ui, row: usize, block: &DocumentBlock) -> TextEditOutput {
        let palette = theme::palette(ui);
        let added = block.has_added_chars();
        let code = matches!(block.kind, Kind::CodeBlock);
        let source = matches!(block.kind, Kind::PlainLine { .. });
        let frame = Frame::new()
            .inner_margin(Margin::symmetric(12, if code { 10 } else { 0 }))
            .fill(if self.target.is_some_and(|t| t.block == row) {
                palette.selected_color()
            } else if code {
                palette.sidebar_color()
            } else if source && added {
                palette.added_fill_color()
            } else {
                Color32::TRANSPARENT
            });
        let output = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let marker = match block.kind {
                Kind::ListItem => "•".into(),
                Kind::PlainLine { line_number } => format!("{line_number:>4}"),
                _ => return self.block(ui, row, block, &palette),
            };
            ui.horizontal_top(|ui| {
                ui.label(
                    RichText::new(marker)
                        .monospace()
                        .color(palette.muted_color()),
                );
                self.block(ui, row, block, &palette)
            })
            .inner
        });
        if added {
            Self::addition_marker(ui, output.response.rect, &palette);
        }
        output.inner
    }
    fn deletions(&mut self, ui: &mut Ui, items: &[BaseDeletionIndicator]) {
        let palette = theme::palette(ui);
        for item in items {
            let lines = item.base_lines;
            let selected = self
                .deletion
                .is_some_and(|n| (lines.start_line..=lines.end_line).contains(&n));
            let label = if item.deleted_line_count == 1 {
                format!("− 1 line   ·   Base {}", lines.start_line)
            } else {
                format!(
                    "− {} lines   ·   Base {}–{}",
                    item.deleted_line_count, lines.start_line, lines.end_line
                )
            };
            if self.reference {
                ui.colored_label(palette.error_color(), label);
                continue;
            }
            let suffix = if ui.available_width() < 286. {
                "  →"
            } else {
                "    Show source →"
            };
            let mut button = egui::Button::new(
                RichText::new(format!("{label}{suffix}")).color(palette.error_color()),
            )
            .fill(palette.removed_fill_color());
            if selected {
                button = button.stroke(Stroke::new(1., palette.error_color()));
            }
            let response = ui
                .add(button)
                .on_hover_text("Show the removed text in the source pane.");
            if selected {
                self.deletion_visible = ui.clip_rect().intersects(response.rect);
                if self.seek_source {
                    self.reveal = Some(response.rect);
                }
            }
            if response.clicked() {
                self.click = Some(MarkdownClick::Deletion(lines.start_line));
            }
        }
    }
    fn block(
        &self,
        ui: &mut Ui,
        row: usize,
        block: &DocumentBlock,
        palette: &ShellThemePalette,
    ) -> TextEditOutput {
        let palette = *palette;
        let mut content = block.text.as_str();
        let mut layout = |ui: &Ui, _: &dyn egui::TextBuffer, width: f32| {
            let mut job = LayoutJob::default();
            job.wrap.max_width = width;
            let mut index = 0;
            let mixed = block.added_char_mask.contains(&false);
            for run in &block.runs {
                let mut format = Self::format(block.kind, run.style, &palette);
                format.font_id.size *= self.text_scale;
                let base_color = format.color;
                let mut start = 0;

                for (offset, _) in run.text.char_indices() {
                    let added = mixed && block.added_char_mask[index];
                    let marked = self.drafts.iter().any(|d| {
                        d.side == DiffSide::Head
                            && block.char_is_in_byte_range(index, &d.byte_range)
                    });
                    let found = self
                        .source_match
                        .is_some_and(|bytes| block.char_is_in_byte_range(index, &bytes));
                    let color = if found {
                        palette.accent_ink_color()
                    } else {
                        base_color
                    };
                    let background = if found {
                        palette.warning_color()
                    } else if added {
                        palette.added_fill_color()
                    } else {
                        Color32::TRANSPARENT
                    };
                    let underline = if marked {
                        Stroke::new(2., palette.warning_color())
                    } else {
                        Stroke::NONE
                    };
                    if format.color != color
                        || format.background != background
                        || format.underline != underline
                    {
                        if offset > start {
                            job.append(&run.text[start..offset], 0., format.clone());
                        }
                        start = offset;
                        format.color = color;
                        format.background = background;
                        format.underline = underline;
                    }
                    index += 1;
                }
                job.append(&run.text[start..], 0., format);
            }
            if let Some(find) = self.find.as_ref() {
                find.highlight(row, &mut job, &palette);
            }
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        TextEdit::multiline(&mut content)
            .frame(egui::Frame::NONE)
            .desired_rows(1)
            .desired_width(f32::INFINITY)
            .layouter(&mut layout)
            .show(ui)
    }
    fn format(kind: Kind, style: TextStyle, palette: &ShellThemePalette) -> TextFormat {
        let font_id = match kind {
            Kind::PlainLine { .. } | Kind::CodeBlock => {
                FontId::monospace(f32::from(DEFAULT_FONT_SIZE))
            }
            _ if style == TextStyle::Code => FontId::monospace(f32::from(DEFAULT_FONT_SIZE)),
            Kind::Heading { level } => {
                FontId::new(30. - 2.5 * f32::from(level), theme::heading_family())
            }
            Kind::TableCell { header: true, .. } => FontId::new(15., theme::heading_family()),
            Kind::TableCell { .. } => FontId::proportional(15.),
            _ if style == TextStyle::Strong => FontId::new(17., theme::heading_family()),
            _ => FontId::proportional(17.),
        };
        let color = match style {
            TextStyle::Link => palette.accent_color(),
            TextStyle::Code => palette.syntax_function.to_color32(),
            _ => palette.text_color(),
        };
        TextFormat {
            font_id,
            color,
            italics: style == TextStyle::Emphasis || kind == Kind::BlockQuote,
            strikethrough: if style == TextStyle::Strikethrough {
                Stroke::new(1., color)
            } else {
                Stroke::NONE
            },
            ..Default::default()
        }
    }
}

/// Keep entire rendered blocks and tables, with headings as context. Source and
/// comment coordinates always remain the original document's block indices.
fn visible_markdown_blocks(
    blocks: &[DocumentBlock],
    source_len: usize,
    added: &[ByteRange],
    targets: &[Option<usize>],
    drafts: &[ByteRange],
) -> Vec<bool> {
    let mut keep: Vec<_> = blocks
        .iter()
        .enumerate()
        .map(|(i, block)| {
            let start = if i == 0 { 0 } else { block.source_start };
            let end = blocks.get(i + 1).map_or(source_len, |b| b.source_start);
            let range = ByteRange { start, end };
            block.has_added_chars()
                || !block.deletions_before.is_empty()
                || added.iter().any(|added| range.overlaps(added))
                || drafts.iter().any(|draft| block.overlaps_byte_range(draft))
                || targets.contains(&Some(i))
        })
        .collect();

    // Filtering never cuts a table's cell sequence or loses a deletion marker.
    let mut i = 0;
    while i < blocks.len() {
        if let Kind::TableCell { columns, .. } = blocks[i].kind {
            let n = table_span(&blocks[i..], columns).max(1);
            if keep[i..i + n].contains(&true) {
                keep[i..i + n].fill(true);
            }
            i += n;
        } else {
            i += 1;
        }
    }
    let mut headings: Vec<(u8, usize)> = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        if let Kind::Heading { level } = block.kind {
            headings.retain(|(previous, _)| *previous < level);
            if keep[i] {
                for &(_, heading) in &headings {
                    keep[heading] = true;
                }
            }
            headings.push((level, i));
        } else if keep[i] {
            for &(_, heading) in &headings {
                keep[heading] = true;
            }
        }
    }
    keep
}

/// Match the same complete-table boundary in both the renderer and filter.
fn table_span(blocks: &[DocumentBlock], columns: usize) -> usize {
    let columns = columns.max(1).min(blocks.len());
    if columns == 0 {
        return 0;
    }
    let mut count = 0;
    for (r, row) in blocks.chunks(columns).enumerate() {
        if row.len() != columns || row.iter().any(|b| !matches!(b.kind, Kind::TableCell { columns: n, header } if n == columns && (r == 0 || !header))) {
            break;
        }
        count += columns;
    }
    count
}

#[cfg(test)]
mod preview_filter_tests {
    use super::*;
    use crate::gui::test_review::markdown_change;

    #[test]
    fn changed_blocks_keep_original_indices_tables_headings_and_deletions() {
        let before = "# Top\n\nUnchanged introduction.\n\n## Edited section\n\nold wording\n\n| Name | Value |\n| --- | --- |\n| A | old |\n| B | stable |\n\n## Other section\n\nUnchanged body.\n\nRemoved final paragraph.\n";
        let after = "# Top\n\nUnchanged introduction.\n\n## Edited section\n\nnew wording\n\n| Name | Value |\n| --- | --- |\n| A | new |\n| B | stable |\n\n## Other section\n\nUnchanged body.\n";
        let (_dir, state) = markdown_change(Some(before), after);
        let doc = state.document.as_ref().unwrap();
        let DocumentContentState::Anchorable {
            source,
            blocks,
            added_byte_ranges,
            trailing_deletions,
        } = &doc.state
        else {
            panic!("expected anchorable Markdown");
        };
        let keep = visible_markdown_blocks(blocks, source.len(), added_byte_ranges, &[], &[]);
        let index = |text: &str| blocks.iter().position(|b| b.text == text).unwrap();
        assert!(!keep[index("Unchanged introduction.")]);
        assert!(keep[index("Edited section")]);
        assert!(keep[index("new wording")]);
        assert!(
            blocks
                .iter()
                .enumerate()
                .filter(|(_, b)| matches!(b.kind, Kind::TableCell { .. }))
                .all(|(i, _)| keep[i])
        );
        assert!(
            !trailing_deletions.is_empty()
                || blocks
                    .iter()
                    .enumerate()
                    .any(|(i, b)| keep[i] && !b.deletions_before.is_empty())
        );
        let original = index("Unchanged introduction.");
        let target = visible_markdown_blocks(
            blocks,
            source.len(),
            added_byte_ranges,
            &[Some(original)],
            &[],
        );
        assert!(target[original]);
        let block = &blocks[original];
        let range = block.resolve_selection(0..9).unwrap().0;
        assert_eq!(&source[range.start..range.end], "Unchanged");
        let draft = visible_markdown_blocks(blocks, source.len(), added_byte_ranges, &[], &[range]);
        assert!(draft[original]);
    }

    #[test]
    fn rendered_changes_only_hides_unchanged_text_and_full_restores_it() {
        use crate::domain::DiffUpdate;
        use eframe::egui::Context;
        use eframe::egui::Pos2;
        use eframe::egui::RawInput;
        use eframe::egui::Rect;
        use eframe::egui::Shape;
        use eframe::egui::vec2;
        let (_dir, mut state) = markdown_change(
            Some("# Example\n\nKeep this paragraph.\n\nOld prose.\n"),
            "# Example\n\nKeep this paragraph.\n\nNew prose.\n",
        );
        let ctx = Context::default();
        theme::configure(&ctx);
        let frame = |state: &mut ReviewWindowState| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 800.))),
                    ..RawInput::default()
                },
                |ui| {
                    let mut notice = None;
                    state.source_controls(ui, &mut notice);
                    assert!(notice.is_none());
                    ReviewBody::show(ui, state);
                },
            );
            output.textures_delta.clear();
            let texts: Vec<String> = output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let Shape::Text(text) = &shape.shape {
                        Some(text.galley.text().to_owned())
                    } else {
                        None
                    }
                })
                .collect();
            texts
        };
        let full = frame(&mut state);
        assert!(full.iter().any(|s| s.contains("Keep this paragraph.")));
        assert!(full.iter().any(|s| s.contains("Changes only")));
        state
            .set_diff(
                DiffUpdate {
                    context: Some(0),
                    ..DiffUpdate::default()
                },
                state.view.view_revision,
            )
            .unwrap();
        let filtered = frame(&mut state);
        assert!(!filtered.iter().any(|s| s.contains("Keep this paragraph.")));
        assert!(filtered.iter().any(|s| s.contains("New prose.")));
        assert!(
            filtered
                .iter()
                .any(|s| s.contains("unchanged Markdown block"))
        );
        state
            .set_diff(
                DiffUpdate {
                    full: true,
                    ..DiffUpdate::default()
                },
                state.view.view_revision,
            )
            .unwrap();
        let restored = frame(&mut state);
        assert!(restored.iter().any(|s| s.contains("Keep this paragraph.")));
    }
}
