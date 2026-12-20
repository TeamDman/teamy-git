use super::AttachedReviewSession;
use super::DefinitionPicker;
use super::PendingScreen;
use super::ReviewPicker;
use super::ReviewWindowState;
use super::Screen;
use super::pinned_definition::PinnedDefinition;
use crate::domain::DefinitionScope;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SourceTarget;
use crate::operations::DefinitionMatch;
use crate::operations::FilesDefinitionsOperation;
use crate::operations::FilesDefinitionsReport;
use crate::operations::FilesDefinitionsRequest;
use crate::operations::OperationError;
use crate::window_ipc::DefinitionAction as Action;
use eframe::egui::Context;
use std::sync::Arc;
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
                scope: DefinitionScope::Auto,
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
        let mut outline_query = String::new();
        let (symbol, path, revision, scope) = match action {
            Action::Prompt => {
                self.picker = Some(ReviewPicker::Definitions(DefinitionPicker::prompt()));
                return Ok(None);
            }
            Action::Resume => {
                let Some(ReviewPicker::Preview(viewer)) = &mut self.picker else {
                    return Err(no_definitions());
                };
                let picker = viewer.definitions.take().ok_or_else(no_definitions)?;
                self.picker = Some(ReviewPicker::Definitions(*picker));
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
                return self.pick_definition(ctx, number, expected_view_revision);
            }
            Action::Rank => return self.rank_declarations(ctx),
            Action::Outline | Action::FilterOutline { .. } => {
                if let Action::FilterOutline { query } = action {
                    FilesDefinitionsReport::validate_query(&query)?;
                    outline_query = query;
                }
                let path = self.state.view.selected_file.clone().ok_or_else(|| {
                    OperationError::InvalidInput {
                        detail: "Select a changed source file to see its outline.".into(),
                    }
                })?;
                if let Some(ReviewPicker::Definitions(picker)) = &mut self.picker
                    && picker.result.as_ref().is_some_and(|r| {
                        r.path.as_ref() == Some(&path)
                            && r.session_id == self.state.session.session_id
                            && r.comparison == self.state.session.comparison
                    })
                {
                    picker.apply_outline(outline_query);
                    return Ok(None);
                }
                (None, Some(path), None, DefinitionScope::Changed)
            }
            Action::AtCursor {
                scope,
                jump_if_unique,
            } => {
                let symbol =
                    self.state
                        .current_symbol()
                        .ok_or_else(|| OperationError::InvalidInput {
                            detail:
                                "Use window jump --line LINE --column COLUMN on a head identifier."
                                    .into(),
                        })?;
                (Some(symbol), None, jump_if_unique, scope)
            }
            Action::Search {
                scope,
                symbol,
                jump_if_unique,
            } => (Some(symbol), None, jump_if_unique, scope),
        };
        if let Some(revision) = revision {
            self.state.require_view(revision)?;
        }
        let request = FilesDefinitionsRequest {
            session_id: self.state.session.session_id.clone(),
            symbol,
            path,
            scope,
        };
        Ok(Some(self.start_definitions(
            ctx,
            request,
            revision,
            outline_query,
        )))
    }

    fn start_definitions(
        &self,
        ctx: &Context,
        request: FilesDefinitionsRequest,
        revision: Option<Revision>,
        outline_query: String,
    ) -> PendingScreen {
        let comparison = self.state.session.comparison.clone();
        let store = self.state.store.clone();
        let cache = Arc::clone(&self.definitions);
        PendingScreen::start(
            ctx.clone(),
            "Searching pinned source files…",
            None,
            move || {
                let report = {
                    // Acquire only on this worker. The UI thread never waits for a lookup.
                    let mut cache = cache.lock().map_err(|_poison| {
                        eyre::eyre!("Reopen the review to resume definition search.")
                    })?;
                    FilesDefinitionsOperation::lookup(&store, request, Some(&mut cache))?
                };
                eyre::ensure!(
                    comparison == report.comparison,
                    "The comparison changed. Search again."
                );
                if let Some(revision) = revision
                    && let [hit] = report.definitions.as_slice()
                    && hit.unchanged
                    && report.skipped_unchanged == 0
                {
                    return PinnedDefinition::new(&report, hit).load(&store, revision, None);
                }
                let mut picker = DefinitionPicker::found(report);
                if !outline_query.is_empty() {
                    picker.apply_outline(outline_query);
                }
                Ok(Screen::Definitions(Box::new(picker), revision))
            },
        )
    }

    fn rank_declarations(&self, ctx: &Context) -> Result<Option<PendingScreen>, OperationError> {
        let report = self
            .picker
            .as_ref()
            .and_then(ReviewPicker::definitions)
            .and_then(|d| d.result.as_ref())
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Look up a name before requesting a local suggestion.".into(),
            })?;
        FilesDefinitionsOperation::can_rank(report)?;
        let (path, line) = self
            .state
            .call_site()
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Select a head line containing the name to rank.".into(),
            })?;
        let report = report.clone();
        let path = path.clone();
        let store = self.state.store.clone();
        Ok(Some(PendingScreen::start_async(
            ctx.clone(),
            "Asking local Julia to compare declarations…",
            None,
            async move {
                let ranked = FilesDefinitionsOperation::rank(store, report, path, line).await?;
                Ok(Screen::Definitions(
                    Box::new(DefinitionPicker::found(ranked)),
                    None,
                ))
            },
        )))
    }

    pub(super) fn finish_definitions(
        &mut self,
        picker: DefinitionPicker,
        jump_if_unique: Option<Revision>,
    ) -> Result<(), OperationError> {
        let report = picker.result.as_ref().ok_or_else(no_definitions)?;
        if report.session_id != self.state.session.session_id
            || report.comparison != self.state.session.comparison
        {
            return Err(OperationError::InvalidInput {
                detail: "The comparison changed. Search again.".into(),
            });
        }
        if let Some(revision) = jump_if_unique
            && let [hit] = report.definitions.as_slice()
            && !hit.unchanged
            && report.skipped_unchanged == 0
        {
            self.visit_declaration(hit, revision)?;
        } else {
            self.picker = Some(ReviewPicker::Definitions(picker));
        }
        Ok(())
    }

    fn pick_definition(
        &mut self,
        ctx: &Context,
        number: usize,
        revision: Revision,
    ) -> Result<Option<PendingScreen>, OperationError> {
        self.state.require_view(revision)?;
        let picker = self
            .picker
            .as_ref()
            .and_then(ReviewPicker::definitions)
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Search for a name or open the file outline before choosing a definition."
                    .into(),
            })?;
        let report = picker.result.as_ref().ok_or_else(no_definitions)?;
        let hit = picker
            .hit(number)
            .ok_or_else(|| OperationError::InvalidInput {
                detail: format!("No definition at result {number}."),
            })?;
        if report.session_id != self.state.session.session_id
            || report.comparison != self.state.session.comparison
        {
            return Err(OperationError::InvalidInput {
                detail: "The comparison changed. Search again.".into(),
            });
        }
        if hit.unchanged {
            let target = PinnedDefinition::new(report, hit);
            let store = self.state.store.clone();
            return Ok(Some(PendingScreen::start(
                ctx.clone(),
                "Opening the pinned declaration…",
                None,
                move || target.load(&store, revision, Some(number)),
            )));
        }
        let hit = hit.clone();
        self.visit_declaration(&hit, revision)?;
        Ok(None)
    }

    fn visit_declaration(
        &mut self,
        hit: &DefinitionMatch,
        revision: Revision,
    ) -> Result<(), OperationError> {
        if !self
            .state
            .files
            .iter()
            .any(|file| file.path == hit.path && file.head_blob_id.as_ref() == Some(&hit.blob_id))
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

fn no_definitions() -> OperationError {
    OperationError::InvalidInput {
        detail: "Open a declaration from the results before resuming definitions.".into(),
    }
}
