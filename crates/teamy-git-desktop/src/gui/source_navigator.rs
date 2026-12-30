use super::ReviewWindowState;
use super::source_rows::SourceRows;
use super::theme;
use crate::document::ReviewDocument;
use crate::document::SourceDiff;
use crate::domain::DiffSide;
use crate::domain::DiffUpdate;
use crate::domain::RenderMode;
use crate::domain::SourcePosition;
use crate::domain::SourceTarget;
use crate::operations::OperationError;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::Vec2;
use std::mem;

#[derive(Debug, Default)]
pub(super) struct SourceNavigator {
    pub definition_to_open: Option<(DiffSide, String)>,
    pub row: Option<usize>,
    /// One-shot initial scroll target used to center the first changed line when
    /// opening a partially modified file without setting an explicit jump cursor.
    pub initial_scroll_row: Option<usize>,
    pub side: Option<DiffSide>,
    pub column: Option<usize>,
    pub offset: Option<Vec2>,
    pub last_size: Vec2,
    last_row_height: f32,
    /// First visible display row and its clipped height. Absolute scroll
    /// offsets drift when a newly opened tab re-estimates offscreen text.
    pub wrapped_top: Option<(usize, f32)>,
    pub wrapped_target_visible: bool,
    reveal: bool,
    input: Option<String>,
    focus: bool,
}

impl SourceNavigator {
    pub fn at(row: Option<usize>, column: Option<usize>, offset: Option<Vec2>) -> Self {
        Self {
            row,
            column,
            offset,
            reveal: true,
            ..Self::default()
        }
    }

    /// Build a fresh navigator for a newly opened document, centering the first
    /// changed line only when the file is partially changed (neither wholly added,
    /// wholly removed, wholly rewritten, nor completely unchanged).
    #[must_use]
    pub fn for_document(doc: Option<&ReviewDocument>) -> Self {
        let initial_scroll_row = doc
            .and_then(|document| document.source_diff.as_ref())
            .and_then(Self::initial_change_row);
        Self {
            initial_scroll_row,
            reveal: true,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn initial_change_row(diff: &SourceDiff) -> Option<usize> {
        if diff.base_text_unavailable {
            return None;
        }
        let first_change = *diff.changes.first()?;
        let has_unchanged_context = diff.lines.iter().any(|line| !line.is_change());
        has_unchanged_context.then_some(first_change)
    }

    pub fn target(&self, diff: &SourceDiff) -> Option<SourceTarget> {
        let point = diff.position(self.row);
        let side = self.side.or(point.side)?;
        let n = match side {
            DiffSide::Base => point.base_line?,
            DiffSide::Head => point.head_line?,
        };
        Some(SourceTarget::line(side, n, self.column))
    }

    pub fn head_byte(&self, diff: &SourceDiff) -> Option<usize> {
        let line = diff.lines.get(self.row?)?;
        let span = line.head_bytes?;
        let offset = self.column.map_or(0, |col| {
            line.text
                .char_indices()
                .nth(col.saturating_sub(1))
                .map_or(line.text.len(), |(i, _)| i)
        });
        Some(span.start + offset)
    }

    pub fn recenter(&mut self) {
        self.offset = None;
        self.wrapped_top = None;
        self.reveal = true;
    }

    pub fn revealing(&self) -> bool {
        self.reveal
    }

    /// Keep a visible jump in view if the reading area shrinks. Leave a
    /// manually scrolled page alone once its target is already off screen.
    #[expect(
        clippy::cast_precision_loss,
        reason = "Row positions are measured in screen points"
    )]
    pub fn scroll_offset(
        &mut self,
        rows: &SourceRows,
        row_height: f32,
        available: Vec2,
        column_x: impl FnOnce(usize, usize) -> (f32, f32),
    ) -> Option<Vec2> {
        let previous = mem::replace(&mut self.last_size, available);
        let mut adjust = mem::take(&mut self.reveal);
        let fresh = adjust && self.offset.is_none();
        let mut offset = self.offset.unwrap_or_default();
        let previous_height = mem::replace(&mut self.last_row_height, row_height);
        if previous_height > 0. && (previous_height - row_height).abs() > f32::EPSILON && !fresh {
            // Preserve the first visible source row, including a partially clipped line.
            offset.y *= row_height / previous_height;
            adjust = true;
        }
        let target_row = self.row.or_else(|| {
            if fresh {
                self.initial_scroll_row.take()
            } else {
                None
            }
        });
        if let Some(row) = target_row {
            let middle = (rows.position(row) as f32 + 0.5) * row_height;
            let relative = middle - offset.y;
            let clipped = available.y < previous.y
                && (0. ..previous.y).contains(&relative)
                && relative + 0.5 * row_height > available.y;
            if fresh || clipped {
                offset.y = (middle - available.y * 0.5).max(0.);
                adjust = true;
            }
            // Use the actual glyph position, including tabs and font fallback.
            // Only perform the extra layout for a jump or a shrinking viewport.
            if let Some(column) = self.column
                && self.row.is_some()
                && (fresh || available.x < previous.x)
            {
                let (x, end) = column_x(row, column);
                let relative = x - offset.x;
                if end - offset.x + 20. > available.x
                    && (fresh || (0. ..previous.x).contains(&relative))
                {
                    // Leave some context before the occurrence while fitting
                    // as much of its full highlighted range as possible.
                    let padding = (available.x - (end - x) - 20.).clamp(0., available.x * 0.35);
                    offset.x = (x - padding).max(0.);
                    adjust = true;
                }
            }
        }
        adjust.then_some(offset)
    }

    pub fn prepare_wrap(&mut self, available: Vec2, reflow: bool) -> bool {
        let previous = mem::replace(&mut self.last_size, available);
        let resized = reflow || (available.x - previous.x).abs() > 1. || available.y < previous.y;
        let visible = mem::take(&mut self.wrapped_target_visible);
        let jump = mem::take(&mut self.reveal);
        (jump && self.offset.is_none()) || (resized && visible)
    }

    pub fn prompt(&mut self) {
        self.input = Some(String::new());
        self.focus = true;
    }

    fn field(&mut self, ui: &mut Ui, notice: &mut Option<String>) -> Option<SourceTarget> {
        self.line_input(
            ui,
            notice,
            "Head line 24:8, base line -24:8 or change #3   Enter to jump   Esc to cancel",
        )
    }

    pub(super) fn variant_target(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
    ) -> Option<SourceTarget> {
        if self.input.is_some() {
            return self.line_input(
                ui,
                notice,
                "Right line 24:8, left line -24:8 or change #3   Enter to jump   Esc to cancel",
            );
        }
        if ui
            .button("Go to")
            .on_hover_text(super::keybinding::hint(
                ui,
                super::UiAction::GoToLine,
                "Go to line or change",
            ))
            .clicked()
        {
            self.prompt();
        }
        None
    }

    fn line_input(
        &mut self,
        ui: &mut Ui,
        notice: &mut Option<String>,
        hint: &str,
    ) -> Option<SourceTarget> {
        let input = self.input.as_mut()?;
        let field = ui
            .add(
                TextEdit::singleline(input)
                    .desired_width(86.)
                    .hint_text("Line:col")
                    .char_limit(42),
            )
            .on_hover_text(hint);
        if self.focus {
            self.focus = false;
            field.request_focus();
        } else if field.lost_focus() {
            let input = self.input.take()?;
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                match Self::parse(input.trim()) {
                    Ok(target) => return Some(target),
                    Err(e) => *notice = Some(e.to_string()),
                }
            }
        }
        None
    }

    fn parse(input: &str) -> eyre::Result<SourceTarget> {
        if let Some(change) = input.strip_prefix('#') {
            return SourceTarget::change(change);
        }
        let (line, base) = input
            .strip_prefix('-')
            .map_or((input, false), |s| (s, true));
        let (number, column) = line
            .split_once(':')
            .map_or((line, None), |(n, c)| (n, Some(c)));
        let positive = |value: &str| {
            value
                .parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| {
                    eyre::eyre!(
                        "Enter a line, line:column, -base line or #change. Numbers start at one."
                    )
                })
        };
        let side = if base { DiffSide::Base } else { DiffSide::Head };
        Ok(SourceTarget::line(
            side,
            positive(number)?,
            column.map(positive).transpose()?,
        ))
    }
}

impl ReviewWindowState {
    /// Update both locations before IPC reports the resulting state. Painting
    /// consumes the reveal later and never has to invalidate a stale heading.
    pub(super) fn follow_source_position(&mut self) {
        if let Some(doc) = &self.document
            && doc.render_mode == RenderMode::SplitMarkdown
            && let Some(diff) = &doc.source_diff
        {
            self.markdown_position.follow_cursor(&self.navigator, diff);
        }
    }

    #[must_use]
    pub fn source_position(&self) -> Option<SourcePosition> {
        let diff = self.document.as_ref()?.source_diff.as_ref()?;
        let mut position = diff.position(self.navigator.row);
        position.column = self.navigator.column;
        position.side = self.navigator.side.or(position.side);
        Some(position)
    }

    /// # Errors
    /// Fails without a source diff or if the requested target does not exist.
    pub fn jump(&mut self, target: SourceTarget) -> Result<(), OperationError> {
        self.jump_with_history(target, true)
    }

    pub(super) fn jump_with_history(
        &mut self,
        target: SourceTarget,
        remember: bool,
    ) -> Result<(), OperationError> {
        let diff = self
            .document
            .as_ref()
            .and_then(|d| d.source_diff.as_ref())
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Open a text file in source view to jump to a line or change. For a Markdown preview, supply --if-revision to open Both.".into(),
            })?;
        let row =
            diff.resolve(target, self.navigator.row)
                .map_err(|e| OperationError::InvalidInput {
                    detail: e.to_string(),
                })?;
        let column = target.column();
        let side = match target {
            SourceTarget::Base(_) => DiffSide::Base,
            SourceTarget::Column { side, .. } => side,
            _ if diff.lines[row].head_line.is_none() => DiffSide::Base,
            _ => DiffSide::Head,
        };
        if remember
            && (
                self.navigator.row,
                self.navigator.column,
                self.navigator.side,
            ) != (Some(row), column, Some(side))
        {
            self.history.remember(self.location());
        }
        self.navigator = SourceNavigator::at(Some(row), column, None);
        self.navigator.side = Some(side);
        self.source_rows.reveal(row);
        self.follow_source_position();
        self.active_selection = None;
        self.selection_error = None;
        Ok(())
    }

    fn preview_jump(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let changes = self.view.diff.context == Some(0);
        if ui.add(Button::selectable(changes, "Changes only"))
            .on_hover_text("Collapse unchanged Markdown blocks. Keep whole changed tables, headings and deletion markers.")
            .clicked()
            && let Err(error) = self.set_diff(DiffUpdate {
                context: (!changes).then_some(0),
                full: changes,
                ..DiffUpdate::default()
            }, self.view.view_revision)
        {
            *notice = Some(error.to_string());
        }
        if self.navigator.input.is_some() {
            if let Some(target) = self.navigator.field(ui, notice)
                && let Err(error) = self.reveal_source(target, self.view.view_revision)
            {
                *notice = Some(error.to_string());
            }
        } else if ui
            .add(Button::new("Go to").frame_when_inactive(false))
            .on_hover_text(super::keybinding::hint(
                ui,
                super::UiAction::GoToLine,
                "Open source beside this preview at a line or change",
            ))
            .clicked()
        {
            self.navigator.prompt();
        }
    }

    pub(super) fn source_controls(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let Some(position) = self.source_position() else {
            if self.can_preview_markdown() {
                self.preview_jump(ui, notice);
            }
            return;
        };
        let mut target = None;
        self.diff_menu(ui, notice);
        let base = position.side == Some(DiffSide::Base);
        let number = if base {
            position.base_line
        } else {
            position.head_line
        };
        if position.change_count > 0 {
            if ui
                .add(Button::new("↓").frame_when_inactive(false))
                .on_hover_text(super::keybinding::hint(
                    ui,
                    super::UiAction::NextChange,
                    "Next change",
                ))
                .clicked()
            {
                target = Some(SourceTarget::Next);
            }
            let count = position.change_count;
            let label = position.change.map_or_else(
                || {
                    if count == 1 {
                        "1 change".to_owned()
                    } else {
                        format!("{count} changes")
                    }
                },
                |i| format!("{i} of {count}"),
            );
            ui.label(theme::secondary(label).size(13.));
            if ui
                .add(Button::new("↑").frame_when_inactive(false))
                .on_hover_text(super::keybinding::hint(
                    ui,
                    super::UiAction::PreviousChange,
                    "Previous change",
                ))
                .clicked()
            {
                target = Some(SourceTarget::Previous);
            }
        }
        if self.navigator.input.is_some() {
            target = target.or_else(|| self.navigator.field(ui, notice));
        } else if ui
            .add(
                Button::new(match (number, position.column) {
                    (Some(line), Some(column)) => {
                        format!("{}{line}:{column}", if base { "Base " } else { "" })
                    }
                    (Some(line), None) => format!("{}{line}", if base { "Base " } else { "" }),
                    (None, _) => "Go to".to_owned(),
                })
                .frame_when_inactive(false),
            )
            .on_hover_text(super::keybinding::hint(
                ui,
                super::UiAction::GoToLine,
                "Go to line, column or change",
            ))
            .clicked()
        {
            self.navigator.prompt();
        }
        if let Some(target) = target
            && let Err(e) = self.jump(target)
        {
            *notice = Some(e.to_string());
        }
    }
}

#[test]
fn zoom_keeps_the_first_visible_row_and_clipped_fraction() {
    let mut nav = SourceNavigator {
        offset: Some(Vec2::new(13., 210.)),
        last_row_height: 20.,
        ..SourceNavigator::default()
    };
    let rows = SourceRows::default();
    let view = Vec2::new(500., 600.);
    let new = nav.scroll_offset(&rows, 24., view, |_, _| unreachable!());
    assert!((new.unwrap() - Vec2::new(13., 252.)).length() < 0.001);
    nav.offset = new;
    assert_eq!(
        nav.scroll_offset(&rows, 24., view, |_, _| unreachable!()),
        None
    );
}

#[test]
fn resize_only_reveals_a_previously_visible_jump() {
    let mut nav = SourceNavigator::at(Some(49), None, None);
    nav.offset = nav.scroll_offset(
        &SourceRows::default(),
        20.,
        Vec2::new(500., 600.),
        |_, _| unreachable!(),
    );
    assert_eq!(nav.offset, Some(Vec2::new(0., 690.)));
    assert_eq!(
        nav.scroll_offset(
            &SourceRows::default(),
            20.,
            Vec2::new(500., 600.),
            |_, _| unreachable!()
        ),
        None
    );
    assert_eq!(
        nav.scroll_offset(
            &SourceRows::default(),
            20.,
            Vec2::new(500., 220.),
            |_, _| unreachable!()
        ),
        Some(Vec2::new(0., 880.))
    );
    nav.offset = Some(Vec2::new(33., 50.));
    assert_eq!(
        nav.scroll_offset(
            &SourceRows::default(),
            20.,
            Vec2::new(500., 160.),
            |_, _| unreachable!()
        ),
        None
    );
}

#[test]
fn line_prompts_accept_columns_on_both_sides() {
    for (query, side) in [("42:3", DiffSide::Head), ("-42:3", DiffSide::Base)] {
        assert_eq!(
            SourceNavigator::parse(query).unwrap(),
            SourceTarget::Column {
                side,
                line: 42,
                column: 3
            }
        );
    }
    for query in [":1", "4:", "0:3", "-3:0", "3:2:1", "#1:2"] {
        let error = SourceNavigator::parse(query).unwrap_err();
        assert!(
            error.to_string().contains("start at one")
                || error.to_string().contains("change number")
        );
    }
}

#[test]
fn columns_follow_real_glyphs_only_when_revealing_or_shrinking() {
    let mut nav = SourceNavigator::at(Some(2), Some(40), None);
    nav.offset = nav.scroll_offset(
        &SourceRows::default(),
        20.,
        Vec2::new(405., 220.),
        |row, column| {
            assert_eq!((row, column), (2, 40));
            (380., 380.)
        },
    );
    assert_eq!(nav.offset, Some(Vec2::ZERO));
    assert_eq!(
        nav.scroll_offset(
            &SourceRows::default(),
            20.,
            Vec2::new(405., 220.),
            |_, _| unreachable!()
        ),
        None
    );
    assert_eq!(
        nav.scroll_offset(
            &SourceRows::default(),
            20.,
            Vec2::new(200., 220.),
            |_, _| (380., 380.)
        ),
        Some(Vec2::new(310., 0.))
    );
    nav.offset = Some(Vec2::new(0., 40.));
    assert_eq!(
        nav.scroll_offset(
            &SourceRows::default(),
            20.,
            Vec2::new(160., 220.),
            |_, _| (380., 380.)
        ),
        None
    );
}

#[test]
fn reveal_the_whole_match_when_the_start_already_fits() {
    let mut nav = SourceNavigator::at(Some(1), Some(25), None);
    let offset = nav
        .scroll_offset(
            &SourceRows::default(),
            20.,
            Vec2::new(365., 215.),
            |_, _| (218., 448.),
        )
        .unwrap();
    assert!(offset.x > 0. && offset.x <= 218.);
    assert!(offset.x + 365. >= 448.);
}

#[test]
fn partially_changed_file_centers_first_change_while_whole_file_changes_stay_at_top() {
    use crate::domain::DiffLine;
    use crate::domain::DiffSettings;
    use crate::domain::LineEnding;

    let make_line = |base: Option<usize>, head: Option<usize>| DiffLine {
        base_line: base,
        head_line: head,
        base_bytes: None,
        head_bytes: None,
        text: "line".into(),
        ending: LineEnding::Lf,
        base_ending: None,
        syntax: Vec::new(),
        inline: None,
    };

    // Partially modified file: 49 unchanged lines, then change at row index 49.
    let mut partial = SourceDiff::default();
    for n in 1..=49 {
        partial.lines.push(make_line(Some(n), Some(n)));
    }
    partial.changes.push(49);
    partial.lines.push(make_line(Some(50), None));
    partial.lines.push(make_line(None, Some(50)));
    assert_eq!(SourceNavigator::initial_change_row(&partial), Some(49));

    let mut nav = SourceNavigator {
        initial_scroll_row: SourceNavigator::initial_change_row(&partial),
        reveal: true,
        ..SourceNavigator::default()
    };
    let rows = SourceRows::build(&partial, DiffSettings::default());
    let offset = nav
        .scroll_offset(&rows, 20., Vec2::new(500., 600.), |_, _| unreachable!())
        .expect("initial scroll offset");
    // Row 49 center = 49.5 * 20 = 990; centered in 600px viewport -> 990 - 300 = 690.
    assert_eq!(offset, Vec2::new(0., 690.));
    assert_eq!(
        nav.row, None,
        "initial scroll must not set an explicit jump row"
    );
    assert_eq!(
        nav.initial_scroll_row, None,
        "one-shot initial scroll is consumed"
    );

    // Wholly added file: no unchanged context lines -> stay at top.
    let added = SourceDiff {
        lines: vec![make_line(None, Some(1)), make_line(None, Some(2))],
        changes: vec![0],
        ..SourceDiff::default()
    };
    assert_eq!(SourceNavigator::initial_change_row(&added), None);

    // Wholly removed file: no unchanged context lines -> stay at top.
    let deleted = SourceDiff {
        lines: vec![make_line(Some(1), None), make_line(Some(2), None)],
        changes: vec![0],
        ..SourceDiff::default()
    };
    assert_eq!(SourceNavigator::initial_change_row(&deleted), None);

    // Wholly rewritten file (every line removed and replaced): stay at top.
    let rewritten = SourceDiff {
        lines: vec![make_line(Some(1), None), make_line(None, Some(1))],
        changes: vec![0],
        ..SourceDiff::default()
    };
    assert_eq!(SourceNavigator::initial_change_row(&rewritten), None);
}
