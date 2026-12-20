use super::AttachedReviewSession;
use super::PendingScreen;
use super::ReviewPicker;
use super::Screen;
use super::TreeBrowser;
use crate::domain::DiffSide;
use crate::domain::PinnedEntryKind;
use crate::operations::FilesBrowseOperation;
use crate::operations::FilesBrowseRequest;
use crate::operations::OperationError as Error;
use crate::window_ipc::BrowseAction as Action;
use crate::window_ipc::BrowseSnapshot;
use crate::window_ipc::PreviewAction;
use eframe::egui::Context;

fn invalid(detail: &str) -> Error {
    Error::InvalidInput {
        detail: detail.to_owned(),
    }
}

impl ReviewPicker {
    pub(super) fn browser_snapshot(&self) -> Option<BrowseSnapshot> {
        if let Self::Browse(browser) = self {
            Some(browser.snapshot())
        } else {
            None
        }
    }
}

impl AttachedReviewSession {
    fn browser_mut(&mut self) -> Result<&mut TreeBrowser, Error> {
        if let Some(ReviewPicker::Browse(browser)) = &mut self.picker
            && browser.current(&self.state)
        {
            return Ok(browser);
        }
        Err(invalid(
            "Open the pinned file browser for this comparison first.",
        ))
    }

    pub(super) fn remember_browser(&mut self) {
        if matches!(self.picker, Some(ReviewPicker::Browse(_)))
            && let Some(ReviewPicker::Browse(browser)) = self.picker.take()
        {
            self.last_browser = Some(browser);
        }
    }

    pub(super) fn finish_browser(&mut self, mut browser: Box<TreeBrowser>) -> Result<(), Error> {
        if !browser.current(&self.state) {
            return Err(invalid(
                "The pinned comparison changed. Browse the new revision.",
            ));
        }
        browser.annotate(&self.state);
        self.last_browser = None;
        self.picker = Some(ReviewPicker::Browse(browser));
        Ok(())
    }

    fn resume_browser(&mut self, request: &mut FilesBrowseRequest) -> bool {
        self.remember_browser();
        let reference = match &self.picker {
            Some(ReviewPicker::Preview(viewer)) if viewer.report.link.is_none() => {
                Some(&viewer.report)
            }
            _ => None,
        };
        if let Some(mut previous) = self.last_browser.take()
            && previous.current(&self.state)
            && reference.is_none_or(|r| previous.shows(r))
        {
            previous.resume();
            previous.annotate(&self.state);
            self.picker = Some(ReviewPicker::Browse(previous));
            return true;
        }
        // A direct preview has no originating search page. Browse its own
        // directory on the same side, even if a different search was open.
        if let Some(reference) = reference {
            request.side = reference.side;
            request.directory = reference.path.parent_dirs().pop();
        }
        false
    }

    pub(super) fn browse(
        &mut self,
        ctx: &Context,
        action: Action,
    ) -> Result<Option<PendingScreen>, Error> {
        let session_id = self.state.session.session_id.clone();
        let mut request = FilesBrowseRequest {
            session_id,
            side: DiffSide::Head,
            directory: None,
            query: String::new(),
            recursive: false,
            offset: 0,
            limit: FilesBrowseOperation::PAGE_SIZE,
        };
        match action {
            Action::List {
                side,
                directory,
                query,
                recursive,
                offset,
            } => {
                request.side = side;
                request.directory = directory;
                request.query = query;
                request.recursive = recursive;
                request.offset = offset;
            }
            Action::Dismiss => {
                self.remember_browser();
                return Ok(None);
            }
            Action::Resume => {
                if self.resume_browser(&mut request) {
                    return Ok(None);
                }
            }
            Action::Page { forward } => {
                let browser = self.browser_mut()?;
                request.side = browser.report.side;
                request.offset = browser
                    .page(forward)
                    .ok_or_else(|| invalid("There are no more files in that direction."))?;
                request.directory.clone_from(&browser.report.directory);
                request.query.clone_from(&browser.report.query);
                request.recursive = browser.report.recursive;
            }
            Action::Parent => {
                let browser = self.browser_mut()?;
                request.side = browser.report.side;
                let current = browser
                    .report
                    .directory
                    .as_ref()
                    .ok_or_else(|| invalid("Already at the root."))?;
                request.directory = current.parent_dirs().pop();
            }
            Action::Pick {
                number,
                expected_view_revision,
            } => {
                self.state.require_view(expected_view_revision)?;
                let browser = self.browser_mut()?;
                request.side = browser.report.side;
                let entry = browser
                    .select(number)
                    .ok_or_else(|| invalid("Choose an entry number on the current page."))?;
                let path = entry.path.clone();
                if entry.kind == PinnedEntryKind::Directory {
                    request.directory = Some(path);
                } else {
                    return self.preview(
                        ctx,
                        PreviewAction::Open {
                            side: request.side,
                            path,
                            lines: None,
                            expected_view_revision,
                        },
                    );
                }
            }
        }
        let store = self.state.store.clone();
        Ok(Some(PendingScreen::start(
            ctx.clone(),
            "Reading pinned paths…",
            None,
            move || {
                let report = FilesBrowseOperation::execute(&store, request)?;
                Ok(Screen::Browse(Box::new(TreeBrowser::new(report))))
            },
        )))
    }
}
