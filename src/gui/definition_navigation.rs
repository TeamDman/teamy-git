use super::AttachedReviewSession;
use super::DefinitionPicker;
use super::PendingScreen;
use super::ReviewWindowState;
use super::Screen;
use crate::domain::Revision;
use crate::domain::SourceTarget;
use crate::operations::FilesDefinitionsOperation;
use crate::operations::FilesDefinitionsReport;
use crate::operations::OperationError;
use crate::window_ipc::DefinitionAction as Action;
use eframe::egui::Context;
use teamy_git_symbols::SourceLanguage;

impl ReviewWindowState {
    pub(super) fn supports_definitions(&self) -> bool {
        self.document
            .as_ref()
            .filter(|doc| doc.blob_id.is_some() && doc.source_diff.is_some())
            .and_then(|doc| doc.path.extension())
            .and_then(SourceLanguage::for_extension)
            .is_some_and(SourceLanguage::has_declarations)
    }

    pub(super) fn current_definition(&self) -> Action {
        self.active_selection
            .as_ref()
            .map(|a| a.raw_source_slice.trim())
            .filter(|name| !name.is_empty() && name.chars().all(identifier_part))
            .or(self.navigator.caret.as_deref())
            .map_or(Action::Prompt, |name| Action::Search {
                symbol: name.to_owned(),
                jump_if_unique: Some(self.view.view_revision),
            })
    }
}

impl AttachedReviewSession {
    pub(super) fn definition(
        &mut self,
        ctx: &Context,
        action: Action,
    ) -> Result<Option<PendingScreen>, OperationError> {
        let (symbol, path, revision) = match action {
            Action::Prompt => {
                self.definitions = Some(DefinitionPicker::prompt());
                return Ok(None);
            }
            Action::Dismiss => {
                self.definitions = None;
                return Ok(None);
            }
            Action::Pick {
                number,
                expected_view_revision,
            } => {
                self.pick_definition(number, expected_view_revision)?;
                return Ok(None);
            }
            Action::Outline => {
                let path = self.state.view.selected_file.clone().ok_or_else(|| {
                    OperationError::InvalidInput {
                        detail: "Select a changed source file to see its outline.".into(),
                    }
                })?;
                (None, Some(path), None)
            }
            Action::Search {
                symbol,
                jump_if_unique,
            } => (Some(symbol), None, jump_if_unique),
        };
        let store = self.state.store.clone();
        let session = self.state.session.session_id.clone();
        Ok(Some(PendingScreen::start(
            ctx.clone(),
            "Searching changed source files…",
            None,
            move || {
                let report = FilesDefinitionsOperation::execute(&store, session, symbol, path)?;
                Ok(Screen::Definitions(Box::new(report), revision))
            },
        )))
    }

    pub(super) fn finish_definitions(
        &mut self,
        report: FilesDefinitionsReport,
        jump_if_unique: Option<Revision>,
    ) -> Result<(), OperationError> {
        if report.session_id != self.state.session.session_id
            || report.comparison != self.state.session.comparison
        {
            return Err(OperationError::InvalidInput {
                detail: "The comparison changed. Search again.".into(),
            });
        }
        let unique = report.definitions.len() == 1;
        self.definitions = Some(DefinitionPicker::found(report));
        if unique && let Some(revision) = jump_if_unique {
            self.pick_definition(1, revision)?;
        }
        Ok(())
    }

    fn pick_definition(&mut self, number: usize, revision: Revision) -> Result<(), OperationError> {
        let report = self
            .definitions
            .as_ref()
            .and_then(|picker| picker.result.as_ref())
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Search for a name or open the file outline before choosing a definition."
                    .into(),
            })?;
        let hit = number
            .checked_sub(1)
            .and_then(|i| report.definitions.get(i))
            .ok_or_else(|| OperationError::InvalidInput {
                detail: format!("No definition at result {number}."),
            })?;
        if report.session_id != self.state.session.session_id
            || report.comparison != self.state.session.comparison
            || !self.state.files.iter().any(|file| {
                file.path == hit.path && file.head_blob_id.as_ref() == Some(&hit.blob_id)
            })
        {
            return Err(OperationError::InvalidInput {
                detail: "The comparison changed. Search again.".into(),
            });
        }
        // An inter-file definition jump is one visit. Don't insert a stop
        // at the top of the destination file on the way back.
        let within_file = self.state.view.selected_file.as_ref() == Some(&hit.path);
        self.state.select_file(hit.path.clone(), Some(revision))?;
        self.state
            .jump_with_history(SourceTarget::Head(hit.declaration.line), within_file)?;
        self.definitions = None;
        Ok(())
    }
}

fn identifier_part(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$' | '#')
}

/// egui positions a caret between Unicode scalar values, including just after a name.
pub(super) fn symbol_at(text: &str, character: usize) -> Option<String> {
    let byte = text
        .char_indices()
        .nth(character)
        .map_or(text.len(), |(i, _)| i);
    let (prefix, suffix) = text.split_at(byte);
    let start = prefix.trim_end_matches(identifier_part).len();
    let end = suffix
        .find(|c| !identifier_part(c))
        .map_or(text.len(), |i| byte + i);
    (start < end).then(|| text[start..end].to_owned())
}

#[test]
fn symbol_near_a_unicode_caret() {
    assert_eq!(symbol_at("a.ƒoo(π)", 3).as_deref(), Some("ƒoo"));
    assert_eq!(symbol_at("a.ƒoo(π)", 5).as_deref(), Some("ƒoo"));
    assert_eq!(symbol_at("a.ƒoo(π)", 6).as_deref(), Some("π"));
    assert_eq!(symbol_at("→ $value_2", 5).as_deref(), Some("$value_2"));
    assert_eq!(symbol_at("a  b", 2), None);
    assert_eq!(symbol_at("a  b", 4).as_deref(), Some("b"));
    assert_eq!(symbol_at("", 0), None);
}
