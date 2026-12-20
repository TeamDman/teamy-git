use super::AttachedReviewSession;
use super::DefinitionPicker;
use super::PendingScreen;
use super::ReviewPicker;
use super::ReviewWindowState;
use super::Screen;
use crate::domain::DefinitionScope;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SourceTarget;
use crate::operations::FilesDefinitionsOperation;
use crate::operations::FilesDefinitionsReport;
use crate::operations::OperationError;
use crate::window_ipc::DefinitionAction as Action;
use eframe::egui::Context;
use teamy_git_symbols::SourceLanguage;
use teamy_git_symbols::identifier_part;
use teamy_git_symbols::symbol_at;

impl ReviewWindowState {
    pub(super) fn call_site(&self) -> Option<(&RepoRelativePath, usize)> {
        Some((
            self.view.selected_file.as_ref()?,
            self.source_position()?.head_line?,
        ))
    }

    pub(super) fn supports_definitions(&self) -> bool {
        self.document
            .as_ref()
            .filter(|doc| doc.blob_id.is_some() && doc.source_diff.is_some())
            .and_then(|doc| doc.path.extension())
            .and_then(SourceLanguage::for_extension)
            .is_some_and(SourceLanguage::has_declarations)
    }

    fn current_symbol(&self) -> Option<String> {
        self.active_selection
            .as_ref()
            .map(|a| a.raw_source_slice.trim())
            .filter(|name| !name.is_empty() && name.chars().all(identifier_part))
            .map(str::to_owned)
            .or_else(|| {
                let diff = self.document.as_ref()?.source_diff.as_ref()?;
                let line = diff.lines.get(self.navigator.row?)?;
                line.head_line?;
                symbol_at(&line.text, self.navigator.column?.checked_sub(1)?)
            })
    }

    pub(super) fn current_definition(&self) -> Action {
        self.current_symbol()
            .map_or(Action::Prompt, |symbol| Action::Search {
                symbol,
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
                self.picker = Some(ReviewPicker::Definitions(DefinitionPicker::prompt()));
                return Ok(None);
            }
            Action::Dismiss => {
                if matches!(self.picker, Some(ReviewPicker::Definitions(_))) {
                    self.picker = None;
                }
                return Ok(None);
            }
            Action::Pick {
                number,
                expected_view_revision,
            } => {
                self.pick_definition(number, expected_view_revision)?;
                return Ok(None);
            }
            Action::Rank => {
                let report = self
                    .picker
                    .as_ref()
                    .and_then(ReviewPicker::definitions)
                    .and_then(|d| d.result.as_ref())
                    .ok_or_else(|| OperationError::InvalidInput {
                        detail: "Look up a name before requesting a local suggestion.".into(),
                    })?;
                FilesDefinitionsOperation::can_rank(report)?;
                let (path, line) =
                    self.state
                        .call_site()
                        .ok_or_else(|| OperationError::InvalidInput {
                            detail: "Select a head line containing the name to rank.".into(),
                        })?;
                let report = report.clone();
                let path = path.clone();
                let store = self.state.store.clone();
                return Ok(Some(PendingScreen::start_async(
                    ctx.clone(),
                    "Asking local Julia to compare declarations…",
                    None,
                    async move {
                        let ranked =
                            FilesDefinitionsOperation::rank(store, report, path, line).await?;
                        Ok(Screen::Definitions(Box::new(ranked), None))
                    },
                )));
            }
            Action::Outline => {
                let path = self.state.view.selected_file.clone().ok_or_else(|| {
                    OperationError::InvalidInput {
                        detail: "Select a changed source file to see its outline.".into(),
                    }
                })?;
                (None, Some(path), None)
            }
            Action::AtCursor { jump_if_unique } => {
                let symbol =
                    self.state
                        .current_symbol()
                        .ok_or_else(|| OperationError::InvalidInput {
                            detail:
                                "Use window jump --line LINE --column COLUMN on a head identifier."
                                    .into(),
                        })?;
                (Some(symbol), None, jump_if_unique)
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
                let report = FilesDefinitionsOperation::search(
                    &store,
                    session,
                    symbol,
                    path,
                    DefinitionScope::Changed,
                )?;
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
        self.picker = Some(ReviewPicker::Definitions(DefinitionPicker::found(report)));
        if unique && let Some(revision) = jump_if_unique {
            self.pick_definition(1, revision)?;
        }
        Ok(())
    }

    fn pick_definition(&mut self, number: usize, revision: Revision) -> Result<(), OperationError> {
        let report = self
            .picker
            .as_ref()
            .and_then(ReviewPicker::definitions)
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
        self.state.visit_source(
            hit.path.clone(),
            SourceTarget::Column {
                side: DiffSide::Head,
                line: hit.declaration.line,
                column: hit.declaration.column,
            },
            revision,
        )?;
        self.picker = None;
        Ok(())
    }
}
