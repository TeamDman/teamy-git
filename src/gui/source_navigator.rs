use super::ReviewWindowState;
use super::theme;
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
    pub caret: Option<String>,
    pub definition_to_open: Option<String>,
    pub row: Option<usize>,
    pub offset: Option<Vec2>,
    last_height: f32,
    reveal: bool,
    input: Option<String>,
    focus: bool,
}

impl SourceNavigator {
    pub fn at(row: Option<usize>, offset: Option<Vec2>) -> Self {
        Self {
            row,
            offset,
            reveal: true,
            ..Self::default()
        }
    }

    /// Keep a visible jump in view if the reading area shrinks. Leave a
    /// manually scrolled page alone once its target is already off screen.
    #[expect(
        clippy::cast_precision_loss,
        reason = "Row positions are measured in screen points"
    )]
    pub fn scroll_offset(&mut self, row_height: f32, available: f32) -> Option<Vec2> {
        let previous_height = mem::replace(&mut self.last_height, available);
        let reveal = mem::take(&mut self.reveal);
        let offset = self.offset.unwrap_or_default();
        if let Some(row) = self.row {
            let middle = (row as f32 + 0.5) * row_height;
            let relative = middle - offset.y;
            let clipped = available < previous_height
                && (0. ..previous_height).contains(&relative)
                && relative + 0.5 * row_height > available;
            if (reveal && self.offset.is_none()) || clipped {
                return Some(Vec2::new(offset.x, (middle - available * 0.5).max(0.)));
            }
        }
        reveal.then_some(offset)
    }

    pub fn prompt(&mut self) {
        self.input = Some(String::new());
        self.focus = true;
    }

    fn field(&mut self, ui: &mut Ui, notice: &mut Option<String>) -> Option<SourceTarget> {
        let input = self.input.as_mut()?;
        let field = ui
            .add(
                TextEdit::singleline(input)
                    .desired_width(86.)
                    .hint_text("Line")
                    .char_limit(24),
            )
            .on_hover_text("Head line, -base line or #change   Enter to jump   Esc to cancel");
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
        let n = line
            .parse::<usize>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| eyre::eyre!("Enter a head line, -base line or #change"))?;
        Ok(if base {
            SourceTarget::Base(n)
        } else {
            SourceTarget::Head(n)
        })
    }
}

impl ReviewWindowState {
    #[must_use]
    pub fn source_position(&self) -> Option<SourcePosition> {
        let diff = self.document.as_ref()?.source_diff.as_ref()?;
        Some(diff.position(self.navigator.row))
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
                detail: "Open a text file in source view to jump to a line or change.".into(),
            })?;
        let row =
            diff.resolve(target, self.navigator.row)
                .map_err(|e| OperationError::InvalidInput {
                    detail: e.to_string(),
                })?;
        if remember && self.navigator.row != Some(row) {
            self.history.remember(self.location());
        }
        self.navigator = SourceNavigator::at(Some(row), None);
        self.jump_to_draft_id = None;
        self.active_selection = None;
        self.selection_error = None;
        Ok(())
    }

    pub(super) fn source_controls(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let Some(position) = self.source_position() else {
            return;
        };
        let mut target = None;
        if position.change_count > 0 {
            if ui
                .add(Button::new("↓").frame_when_inactive(false))
                .on_hover_text("Next change   F7")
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
                .on_hover_text("Previous change   Shift+F7")
                .clicked()
            {
                target = Some(SourceTarget::Previous);
            }
        }
        if self.navigator.input.is_some() {
            target = target.or_else(|| self.navigator.field(ui, notice));
        } else if ui
            .add(Button::new("Go to").frame_when_inactive(false))
            .on_hover_text("Go to line or change   Ctrl+G")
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
fn resize_only_reveals_a_previously_visible_jump() {
    let mut nav = SourceNavigator::at(Some(49), None);
    nav.offset = nav.scroll_offset(20., 600.);
    assert_eq!(nav.offset, Some(Vec2::new(0., 690.)));
    assert_eq!(nav.scroll_offset(20., 600.), None);
    assert_eq!(nav.scroll_offset(20., 220.), Some(Vec2::new(0., 880.)));
    nav.offset = Some(Vec2::new(33., 50.));
    assert_eq!(nav.scroll_offset(20., 160.), None);
}
