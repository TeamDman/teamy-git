use super::AttachedReviewSession;
use super::FindBar;
use super::PendingScreen;
use super::PickerList;
use super::ReviewPicker;
use super::Screen;
use super::SearchPicker;
use crate::domain::DiffSide;
use crate::domain::Revision;
use crate::domain::SourceTarget;
use crate::operations::FilesSearchOperation;
use crate::operations::FilesSearchReport;
use crate::operations::FilesSearchRequest;
use crate::operations::OperationError;
use crate::window_ipc::SearchAction as Action;
use eframe::egui::Context;

impl AttachedReviewSession {
    pub(super) fn search(
        &mut self,
        ctx: &Context,
        action: Action,
    ) -> Result<Option<PendingScreen>, OperationError> {
        let (options, offset) = match action {
            Action::Prompt => {
                self.remember_search();
                let mut picker = self.last_search.take().unwrap_or_default();
                if picker
                    .result
                    .as_ref()
                    .is_some_and(|r| !self.current_search(r))
                {
                    picker.result = None;
                }
                if let Some(selection) = &self.state.active_selection
                    && selection.raw_source_slice.len() <= 1024
                    && !selection.raw_source_slice.contains(['\n', '\r'])
                {
                    selection
                        .raw_source_slice
                        .clone_into(&mut picker.options.find.text);
                    picker.result = None;
                }
                picker.error = None;
                picker.focus = true;
                self.picker = Some(ReviewPicker::Search(picker));
                return Ok(None);
            }
            Action::Dismiss => {
                self.remember_search();
                return Ok(None);
            }
            Action::Pick {
                number,
                expected_view_revision,
            } => {
                self.pick_occurrence(number, expected_view_revision)?;
                return Ok(None);
            }
            Action::Page { forward } => {
                let (picker, report) = self.open_search()?;
                let offset = SearchPicker::page(report, forward).ok_or_else(|| {
                    OperationError::InvalidInput {
                        detail: "There are no more results in that direction.".into(),
                    }
                })?;
                (picker.options.clone(), offset)
            }
            Action::Run { options, offset } => (options, offset),
        };
        let store = self.state.store.clone();
        let request = FilesSearchRequest {
            session_id: self.state.session.session_id.clone(),
            filter: self.state.file_filter.clone(),
            path: None,
            options: options.clone(),
            offset,
            limit: FilesSearchOperation::PAGE_SIZE,
        };
        Ok(Some(PendingScreen::start(
            ctx.clone(),
            "Searching pinned source…",
            None,
            move || {
                let report = FilesSearchOperation::execute(&store, request)?;
                Ok(Screen::Search(Box::new(SearchPicker::found(
                    options, report,
                ))))
            },
        )))
    }

    fn current_search(&self, report: &FilesSearchReport) -> bool {
        let session = &self.state.session;
        report.session_id == session.session_id
            && report.comparison == session.comparison
            && report.filter == self.state.file_filter
            && (report.filter.status.is_none()
                || report.session_revision == session.session_revision)
    }

    pub(super) fn finish_search(
        &mut self,
        picker: Box<SearchPicker>,
    ) -> Result<(), OperationError> {
        if !picker
            .result
            .as_ref()
            .is_some_and(|r| self.current_search(r))
        {
            return Err(OperationError::InvalidInput {
                detail: "The comparison or filters changed. Search again.".into(),
            });
        }
        self.last_search = None;
        self.picker = Some(ReviewPicker::Search(picker));
        Ok(())
    }

    fn open_search(&self) -> Result<(&SearchPicker, &FilesSearchReport), OperationError> {
        self.picker
            .as_ref()
            .and_then(ReviewPicker::search)
            .and_then(|p| Some((p, p.result.as_ref()?)))
            .filter(|(_, report)| self.current_search(report))
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Run a search with the current file filters before choosing a result."
                    .into(),
            })
    }

    fn remember_search(&mut self) {
        if matches!(self.picker, Some(ReviewPicker::Search(_)))
            && let Some(ReviewPicker::Search(picker)) = self.picker.take()
        {
            self.last_search = Some(picker);
        }
    }

    fn pick_occurrence(&mut self, number: usize, revision: Revision) -> Result<(), OperationError> {
        let (picker, report) = self.open_search()?;
        let (index, hit) = report
            .matches
            .iter()
            .enumerate()
            .find(|(_, hit)| hit.number == number)
            .ok_or_else(|| OperationError::InvalidInput {
                detail: format!("Match {number} is outside the open results page."),
            })?;
        let options = picker.options.find.clone();
        let (side, line) = if let Some(n) = hit.head_line {
            (DiffSide::Head, n)
        } else if let Some(n) = hit.base_line {
            (DiffSide::Base, n)
        } else {
            return Err(OperationError::InvalidInput {
                detail: "Match is missing a line number.".into(),
            });
        };
        let target = SourceTarget::Column {
            side,
            line,
            column: hit.column,
        };
        let bytes = hit.line_bytes;
        let path = hit.path.clone();
        self.state.visit_source(path, target, revision)?;
        // The current-file bar follows every occurrence in the displayed
        // diff. A page may name a hit beyond its cap. The caret still lands
        // there even if the bar cannot represent that number.
        self.state.find_bar = None;
        if let Some(doc) = &self.state.document
            && let Ok(mut bar) = FindBar::search(doc, options)
            && let Some(selected) = bar
                .hits
                .iter()
                .position(|h| Some(h.row) == self.state.navigator.row && h.bytes == bytes)
        {
            bar.current = selected;
            self.state.find_bar = Some(bar);
        }
        self.remember_search();
        if let Some(picker) = self.last_search.as_mut() {
            picker.list = PickerList::at(index);
        }
        Ok(())
    }
}
