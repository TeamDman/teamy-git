use super::AttachedReviewSession;
use super::LinkPicker;
use super::MarkdownPosition;
use super::PendingScreen;
use super::ReferenceViewer;
use super::ReviewPicker;
use super::ReviewWindowState;
use super::Screen;
use crate::document::DocumentNavigation;
use crate::document::LinkTarget;
use crate::domain::RenderMode;
use crate::domain::Revision;
use crate::domain::SourceTarget;
use crate::operations::FilesLinksOperation;
use crate::operations::FilesPreviewOperation;
use crate::operations::FilesPreviewRequest;
use crate::operations::LinkFilter;
use crate::operations::OperationError as Error;
use crate::window_ipc::LinkAction as Action;
use crate::window_ipc::MarkdownSnapshot;
use crate::window_ipc::PreviewAction;
use eframe::egui::Context;
use std::path::Path;
use std::path::PathBuf;

fn invalid(detail: &str) -> Error {
    Error::InvalidInput {
        detail: detail.to_owned(),
    }
}

impl ReviewWindowState {
    pub(super) fn markdown(&self) -> Option<&DocumentNavigation> {
        let doc = self.document.as_ref()?;
        (doc.render_mode == RenderMode::RenderedMarkdown && self.can_preview_markdown())
            .then_some(&doc.navigation)
    }

    fn check_links(
        &self,
        ctx: &Context,
        query: String,
        filter: LinkFilter,
        repo: Option<String>,
    ) -> Result<PendingScreen, Error> {
        let store = self.store.clone();
        let session_id = self.session.session_id.clone();
        let expected_session = self.session.session_revision;
        let revision = self.view.view_revision;
        let path = self
            .view
            .selected_file
            .clone()
            .ok_or_else(|| invalid("Open a file first."))?;
        let blob = self.document.as_ref().and_then(|doc| doc.blob_id.clone());
        Ok(PendingScreen::start(
            ctx.clone(),
            "Checking pinned links…",
            None,
            move || {
                let report = FilesLinksOperation::check(
                    &store,
                    &session_id,
                    &path,
                    repo.as_deref().map(Path::new),
                )?;
                if report.session_revision != expected_session
                    || Some(&report.head_blob_id) != blob.as_ref()
                {
                    return Err(
                        invalid("The document changed. Reload and check its links again.").into(),
                    );
                }
                Ok(Screen::Links(
                    Box::new(LinkPicker::checked(report, query, filter, repo)),
                    revision,
                ))
            },
        ))
    }

    fn load_preview(
        &self,
        ctx: &Context,
        request: FilesPreviewRequest,
        revision: Revision,
    ) -> PendingScreen {
        let store = self.store.clone();
        PendingScreen::start(
            ctx.clone(),
            "Reading pinned reference…",
            None,
            move || {
                let report = FilesPreviewOperation::execute(&store, request)?;
                Ok(Screen::Preview(
                    Box::new(ReferenceViewer::new(report)),
                    revision,
                ))
            },
        )
    }

    pub(super) fn require_view(&self, expected: Revision) -> Result<(), Error> {
        if self.view.view_revision != expected {
            return Err(invalid(
                "The view changed. Check the current document and view revision.",
            ));
        }
        Ok(())
    }

    fn jump_heading(&mut self, number: usize, expected: Revision) -> Result<(), Error> {
        self.require_view(expected)?;
        if number == 0
            || self
                .markdown()
                .is_none_or(|nav| number > nav.headings.len())
        {
            return Err(invalid("Choose a heading number in this document."));
        }
        let from = self.location();
        self.history.remember(from);
        self.markdown_position = MarkdownPosition::jump(Some(number));
        self.jump_to_draft_id = None;
        Ok(())
    }
}

impl AttachedReviewSession {
    pub(super) fn markdown_snapshot(&self) -> Option<MarkdownSnapshot> {
        let nav = self.state.markdown()?;
        let picker = match &self.picker {
            Some(ReviewPicker::Links(p)) => Some(p.snapshot()),
            _ => None,
        };
        Some(MarkdownSnapshot {
            heading_count: nav.headings.len(),
            link_count: nav.links.len(),
            links_truncated: nav.links_truncated,
            heading: self.state.markdown_position.heading,
            picker,
        })
    }

    pub(super) fn links(
        &mut self,
        ctx: &Context,
        action: Action,
    ) -> Result<Option<PendingScreen>, Error> {
        if matches!(action, Action::Dismiss) {
            if matches!(
                self.picker,
                Some(ReviewPicker::Links(_) | ReviewPicker::Preview(_))
            ) {
                self.picker = None;
            }
            return Ok(None);
        }
        let state = &mut self.state;
        let nav = state
            .markdown()
            .ok_or_else(|| invalid("Open rendered Markdown to follow links and headings."))?;
        match action {
            Action::Show { query, headings } => {
                self.picker = Some(ReviewPicker::Links(Box::new(LinkPicker::new(
                    nav, headings, query,
                ))));
            }
            Action::Check {
                query,
                filter,
                repo,
            } => {
                return state.check_links(ctx, query, filter, repo).map(Some);
            }
            Action::Heading {
                number,
                expected_view_revision,
            } => {
                state.jump_heading(number, expected_view_revision)?;
                self.picker = None;
            }
            Action::Follow {
                number,
                expected_view_revision,
                repo,
            } => {
                state.require_view(expected_view_revision)?;
                let link = number
                    .checked_sub(1)
                    .and_then(|n| nav.links.get(n))
                    .ok_or_else(|| invalid("Choose a link number in this document."))?;
                if repo.is_some() && !matches!(link.target, LinkTarget::Github { .. }) {
                    return Err(invalid("Only a pinned GitHub code link takes --repo."));
                }
                if matches!(link.target, LinkTarget::External | LinkTarget::Unsupported) {
                    if let Some(ReviewPicker::Links(picker)) = &mut self.picker
                        && picker.inspect_number(number)
                    {
                        return Ok(None);
                    }
                    self.picker = Some(ReviewPicker::Links(Box::new(LinkPicker::address(
                        nav, number,
                    ))));
                    return Ok(None);
                }
                let path = state
                    .view
                    .selected_file
                    .clone()
                    .ok_or_else(|| invalid("Open a file first."))?;
                let request = FilesPreviewRequest {
                    session_id: state.session.session_id.clone(),
                    path,
                    link: Some(number),
                    repo: repo.map(PathBuf::from),
                    lines: None,
                    context: None,
                    syntax: true,
                    if_revision: Some(state.session.session_revision),
                };
                return Ok(Some(state.load_preview(
                    ctx,
                    request,
                    expected_view_revision,
                )));
            }
            Action::Dismiss => unreachable!(),
        }
        Ok(None)
    }

    pub(super) fn preview(
        &mut self,
        ctx: &Context,
        action: PreviewAction,
    ) -> Result<Option<PendingScreen>, Error> {
        match action {
            PreviewAction::Open {
                path,
                lines,
                expected_view_revision,
            } => {
                self.state.require_view(expected_view_revision)?;
                let request = FilesPreviewRequest {
                    session_id: self.state.session.session_id.clone(),
                    path,
                    link: None,
                    repo: None,
                    lines,
                    context: None,
                    syntax: true,
                    if_revision: Some(self.state.session.session_revision),
                };
                return Ok(Some(self.state.load_preview(
                    ctx,
                    request,
                    expected_view_revision,
                )));
            }
            PreviewAction::Dismiss => {
                if matches!(self.picker, Some(ReviewPicker::Preview(_))) {
                    self.picker = None;
                }
            }
            PreviewAction::SetMode(mode) => self.viewer()?.set_mode(mode)?,
            PreviewAction::Reveal => self.viewer()?.reveal()?,
        }
        Ok(None)
    }

    fn viewer(&mut self) -> Result<&mut ReferenceViewer, Error> {
        if let Some(ReviewPicker::Preview(viewer)) = &mut self.picker {
            Ok(viewer)
        } else {
            Err(invalid("Open a pinned reference first."))
        }
    }

    pub(super) fn finish_preview(
        &mut self,
        viewer: Box<ReferenceViewer>,
        revision: Revision,
    ) -> Result<(), Error> {
        let state = &mut self.state;
        state.require_view(revision)?;
        let report = &viewer.report;
        if state.session.session_revision != report.session_revision
            || (report.link.is_some() && state.view.selected_file.as_ref() != Some(&report.origin))
        {
            return Err(invalid("The review changed. Follow the reference again."));
        }
        let local = report
            .link
            .and_then(|n| state.markdown()?.links.get(n.checked_sub(1)?))
            .is_some_and(|item| matches!(item.target, LinkTarget::Local { .. }));
        if !local || !state.files.iter().any(|file| file.path == report.path) {
            self.remember_browser();
            self.picker = Some(ReviewPicker::Preview(viewer));
            return Ok(());
        }
        if let Some(range) = report.focus
            && report.heading.is_none()
        {
            state.visit_source(
                report.path.clone(),
                SourceTarget::Head(range.start_line),
                revision,
            )?;
        } else {
            let from = state.location();
            let mode = report
                .path
                .is_markdown()
                .then_some(RenderMode::RenderedMarkdown);
            let view = state.select_view(report.path.clone(), revision, mode)?;
            state.replace_view(view)?;
            state.history.remember(from);
            state.markdown_position = MarkdownPosition::jump(report.heading);
        }
        self.picker = None;
        Ok(())
    }
}
