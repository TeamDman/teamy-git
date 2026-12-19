use super::ReviewWindowState;
use super::theme;
use crate::domain::SourcePosition;
use crate::domain::SourceTarget;
use crate::operations::OperationError;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::TextEdit;
use eframe::egui::Ui;

#[derive(Debug, Default)]
pub(super) struct SourceNavigator {
    pub caret: Option<String>,
    pub definition_to_open: Option<String>,
    pub row: Option<usize>,
    pub reveal: bool,
    input: Option<String>,
    focus: bool,
}

impl SourceNavigator {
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
        self.navigator.caret = None;
        self.navigator.row = Some(row);
        self.navigator.reveal = true;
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
