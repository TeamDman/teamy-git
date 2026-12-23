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
    fn definition_side(&self) -> DiffSide {
        self.active_selection
            .as_ref()
            .map(|a| a.side)
            .or_else(|| self.source_position()?.side)
            .unwrap_or_else(|| {
                if self
                    .current_file()
                    .is_some_and(|file| file.head_blob_id.is_none())
                {
                    DiffSide::Base
                } else {
                    DiffSide::Head
                }
            })
    }

    pub(super) fn call_site(&self, side: DiffSide) -> Option<(&RepoRelativePath, usize)> {
        let file = self.current_file()?;
        let cursor = self.source_position()?;
        let line = match side {
            DiffSide::Base => cursor.base_line?,
            DiffSide::Head => cursor.head_line?,
        };
        Some((file.path_on(side)?, line))
    }

    pub(super) fn supports_definitions(&self) -> bool {
        self.document
            .as_ref()
            .is_some_and(|doc| doc.source_diff.is_some())
            && self
                .current_file()
                .and_then(|file| file.path_on(self.definition_side()))
                .and_then(RepoRelativePath::extension)
                .and_then(SourceLanguage::for_extension)
                .is_some_and(SourceLanguage::has_declarations)
    }

    fn current_symbol(&self) -> Option<(DiffSide, String)> {
        if let Some(selection) = &self.active_selection {
            let name = selection.raw_source_slice.trim();
            if !name.is_empty() && name.chars().all(identifier_part) {
                return Some((selection.side, name.to_owned()));
            }
        }
        let diff = self.document.as_ref()?.source_diff.as_ref()?;
        let line = diff.lines.get(self.navigator.row?)?;
        let name = symbol_at(&line.text, self.navigator.column?.checked_sub(1)?)?;
        Some((self.source_position()?.side?, name))
    }

    pub(super) fn current_definition(&self) -> Action {
        self.current_symbol()
            .map_or(Action::Prompt, |(side, symbol)| Action::Search {
                side,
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
        let (side, symbol, revision, scope) = match action {
            Action::Prompt | Action::PromptOn { .. } => {
                let side = if let Action::PromptOn { side } = action {
                    side
                } else {
                    self.state.definition_side()
                };
                self.picker = Some(ReviewPicker::Definitions(DefinitionPicker::prompt(side)));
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
            Action::RebuildSfm { .. } | Action::PickSfm { .. } | Action::FollowSfm { .. } => {
                return self.sfm_action(ctx, action);
            }
            Action::Rank => return self.rank_declarations(ctx),
            Action::Outline => return self.outline(ctx, None, String::new()),
            Action::FilterOutline { side, query } => return self.outline(ctx, side, query),
            Action::AtCursor {
                scope,
                jump_if_unique,
            } => {
                if let Some(revision) = jump_if_unique {
                    self.state.require_view(revision)?;
                }
                if scope == DefinitionScope::Auto && self.pin_sfm_definition() {
                    return Ok(None);
                }
                let (side, symbol) =
                    self.state
                        .current_symbol()
                        .ok_or_else(|| OperationError::InvalidInput {
                            detail: "Use window jump with --line or --base-line and --column on an identifier."
                                .into(),
                        })?;
                (side, symbol, jump_if_unique, scope)
            }
            Action::Search {
                side,
                scope,
                symbol,
                jump_if_unique,
            } => (side, symbol, jump_if_unique, scope),
        };
        if let Some(revision) = revision {
            self.state.require_view(revision)?;
        }
        let request = FilesDefinitionsRequest {
            side,
            session_id: self.state.session.session_id.clone(),
            symbol: Some(symbol),
            path: None,
            scope,
        };
        Ok(Some(self.start_definitions(
            ctx,
            request,
            revision,
            String::new(),
        )))
    }

    fn sfm_action(
        &mut self,
        ctx: &Context,
        action: Action,
    ) -> Result<Option<PendingScreen>, OperationError> {
        match action {
            Action::RebuildSfm {
                expected_view_revision,
            } => {
                self.state.require_view(expected_view_revision)?;
                self.sfm_definition
                    .start_rebuild(ctx)
                    .map_err(|detail| OperationError::InvalidInput { detail })?;
            }
            Action::PickSfm {
                number,
                expected_view_revision,
            } => {
                self.state.require_view(expected_view_revision)?;
                self.sfm_definition
                    .choose(number, ctx)
                    .map_err(|detail| OperationError::InvalidInput { detail })?;
            }
            Action::FollowSfm {
                tab,
                path,
                line,
                column,
                split,
                expected_view_revision,
            } => {
                self.state.require_view(expected_view_revision)?;
                self.sfm_definition
                    .follow_from_preview(tab, &path, line, column, split)
                    .map_err(|detail| OperationError::InvalidInput { detail })?;
            }
            _ => unreachable!("only SFM actions are dispatched to sfm_action"),
        }
        Ok(None)
    }

    fn outline(
        &mut self,
        ctx: &Context,
        side: Option<DiffSide>,
        query: String,
    ) -> Result<Option<PendingScreen>, OperationError> {
        FilesDefinitionsReport::validate_query(&query)?;
        let previous = self
            .picker
            .as_ref()
            .and_then(ReviewPicker::definitions)
            .and_then(|picker| picker.result.as_ref())
            .filter(|report| report.path.is_some());
        let side = side
            .or_else(|| previous.map(|r| r.side))
            .unwrap_or_else(|| self.state.definition_side());
        let path = self
            .state
            .current_file()
            .and_then(|f| f.path_on(side))
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Choose a source file that exists on the selected side.".into(),
            })?;
        if let Some(ReviewPicker::Definitions(picker)) = &mut self.picker
            && picker.result.as_ref().is_some_and(|r| {
                r.side == side
                    && r.path.as_ref() == Some(path)
                    && r.session_id == self.state.session.session_id
                    && r.comparison == self.state.session.comparison
            })
        {
            picker.apply_outline(query);
            return Ok(None);
        }
        let request = FilesDefinitionsRequest {
            session_id: self.state.session.session_id.clone(),
            symbol: None,
            path: Some(path.clone()),
            scope: DefinitionScope::Changed,
            side,
        };
        Ok(Some(self.start_definitions(ctx, request, None, query)))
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
        let (path, line) =
            self.state
                .call_site(report.side)
                .ok_or_else(|| OperationError::InvalidInput {
                    detail: "Select a source line containing the name on the search side.".into(),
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
            self.visit_declaration(hit, report.side, revision)?;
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
        self.visit_declaration(&hit, report.side, revision)?;
        Ok(None)
    }

    fn visit_declaration(
        &mut self,
        hit: &DefinitionMatch,
        side: DiffSide,
        revision: Revision,
    ) -> Result<(), OperationError> {
        let Some(file) = self.state.files.iter().find(|file| {
            file.path_on(side) == Some(&hit.path) && file.blob_id(side) == Some(&hit.blob_id)
        }) else {
            return Err(OperationError::InvalidInput {
                detail: "The comparison changed. Search again.".into(),
            });
        };
        self.state.visit_source(
            file.path.clone(),
            SourceTarget::Column {
                side,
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
