use super::AttachedReviewSession;
use super::LinkPicker;
use super::MarkdownPosition;
use super::PendingScreen;
use super::ReferenceViewer;
use super::ReviewPicker;
use super::ReviewWindowState;
use super::Screen;
use crate::document::DocumentContentState;
use crate::document::DocumentNavigation;
use crate::document::LinkTarget;
use crate::domain::DiffSide;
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
use std::mem;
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
        (doc.render_mode != RenderMode::PlainSource && self.can_preview_markdown())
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

    fn link_source(&mut self, number: usize, revision: Revision) -> Result<(), Error> {
        self.require_view(revision)?;
        let link = number
            .checked_sub(1)
            .and_then(|n| self.markdown()?.links.get(n))
            .ok_or_else(|| invalid("Choose a link number in this document."))?;
        let doc = self
            .document
            .as_ref()
            .ok_or_else(|| invalid("Open Markdown first."))?;
        let DocumentContentState::Anchorable { source, .. } = &doc.state else {
            return Err(invalid("The current document has no source text."));
        };
        // SourceTarget columns are Unicode characters, not Markdown byte offsets.
        let column = source
            .get(..link.source_bytes.start)
            .and_then(|prefix| prefix.rsplit('\n').next())
            .ok_or_else(|| invalid("The link has no matching source location."))?
            .chars()
            .count()
            + 1;
        let target = SourceTarget::Column {
            side: DiffSide::Head,
            line: link.line,
            column,
        };
        self.visit_source(doc.path.clone(), target, revision)
    }

    fn jump_heading(&mut self, number: usize, expected: Revision) -> Result<(), Error> {
        self.require_view(expected)?;
        let line = number
            .checked_sub(1)
            .and_then(|i| self.markdown()?.headings.get(i))
            .ok_or_else(|| invalid("Choose a heading number in this document."))?
            .line;
        let from = self.location();
        if self.view.render_mode == RenderMode::SplitMarkdown {
            self.jump_with_history(SourceTarget::Head(line), false)?;
        }
        self.history.remember(from);
        self.markdown_position = MarkdownPosition::jump(Some(number));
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

    fn link_list(
        picker: &mut Option<ReviewPicker>,
        nav: &DocumentNavigation,
        number: usize,
        inspecting: bool,
    ) -> Box<LinkPicker> {
        let previous = match picker.take() {
            Some(ReviewPicker::Links(list)) => Some(list),
            Some(ReviewPicker::Preview(viewer)) => viewer.links,
            _ => None,
        };
        if let Some(mut list) = previous
            && list.select_number(number, inspecting)
        {
            return list;
        }
        let mut list = LinkPicker::new(nav, false, String::new());
        list.select_number(number, inspecting);
        Box::new(list)
    }

    fn resume_links(&mut self) -> Result<(), Error> {
        if let Some(ReviewPicker::Links(list)) = &mut self.picker
            && list.resume()
        {
            return Ok(());
        }
        if let Some(ReviewPicker::Preview(viewer)) = &mut self.picker
            && let Some(list) = viewer.links.take()
        {
            self.picker = Some(ReviewPicker::Links(list));
            return Ok(());
        }
        Err(invalid(
            "Open a pinned reference or link address before resuming links.",
        ))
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
            Action::Resume => self.resume_links()?,
            Action::Source {
                number,
                expected_view_revision,
            } => {
                state.link_source(number, expected_view_revision)?;
                self.picker = None;
            }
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
                    let picker = Self::link_list(&mut self.picker, nav, number, true);
                    self.picker = Some(ReviewPicker::Links(picker));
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
                    side: DiffSide::Head,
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
                side,
                lines,
                expected_view_revision,
            } => {
                self.state.require_view(expected_view_revision)?;
                let request = FilesPreviewRequest {
                    session_id: self.state.session.session_id.clone(),
                    path,
                    link: None,
                    side,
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
            PreviewAction::SetSourcePercent(percent) => {
                self.viewer()?.set_source_percent(percent)?;
            }
            PreviewAction::SetWrap(wrap) => self.viewer()?.set_wrap(wrap),
            PreviewAction::GoTo(lines) => self.viewer()?.go_to(lines)?,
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
        mut viewer: Box<ReferenceViewer>,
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
            if let Some(number) = report.link
                && let Some(nav) = state.markdown()
            {
                viewer.links = Some(Self::link_list(&mut self.picker, nav, number, false));
            }
            if let Some(number) = viewer.definition_number {
                let Some(ReviewPicker::Definitions(picker)) = &mut self.picker else {
                    return Err(invalid("Search for the definition again."));
                };
                picker.reveal(number);
                viewer.definitions = Some(Box::new(mem::take(picker)));
            }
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
            let mode = (report.path.is_markdown()
                && state.view.render_mode != RenderMode::SplitMarkdown)
                .then_some(RenderMode::RenderedMarkdown);
            let view = state.select_view(report.path.clone(), revision, mode)?;
            state.replace_view(view)?;
            state.history.remember(from);
            if state.view.render_mode == RenderMode::SplitMarkdown
                && let Some(focus) = report.focus
            {
                state.jump_with_history(SourceTarget::Head(focus.start_line), false)?;
            }
            state.markdown_position = MarkdownPosition::jump(report.heading);
        }
        self.picker = None;
        Ok(())
    }
}
