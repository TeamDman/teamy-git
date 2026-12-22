use super::ChangedFileReport;
use super::ExplorerMeasurement;
use super::ExplorerPage;
use super::ExplorerRange;
use super::ExplorerRow;
use super::ExplorerRowsReport;
use super::FileTree;
use super::FilesListOperation;
use super::FilesListRequest;
use super::OperationError;
use super::TreeRow;
use super::ViewShowReport;
use super::ViewShowRequest;
use super::ViewportStatus;
use crate::domain::ExplorerLayout;
use crate::domain::FileFilter;
use crate::domain::StateProvenance;
use crate::domain::WindowId;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct ExplorerRowsOperation;

impl ExplorerRowsOperation {
    /// Read the saved Explorer in display order without changing the view.
    /// # Errors
    /// Returns bad page limits, missing views or pinned comparison read errors.
    pub fn execute(
        store: &SessionStore,
        request: ViewShowRequest,
        page: ExplorerPage,
    ) -> Result<ExplorerRowsReport, OperationError> {
        page.validate()?;
        let view = store.load_view(&request.session_id, &request.view_id)?;
        let mut list = FilesListOperation::execute(
            store,
            FilesListRequest {
                session_id: request.session_id,
            },
        )?;
        let view = ViewShowReport::saved(list.session_revision, view);
        let tree;
        let items = match view.explorer_layout {
            ExplorerLayout::List => {
                let sort = view.explorer_sort;
                list.files.sort_unstable_by(|a, b| {
                    sort.rank(a.change_kind)
                        .cmp(&sort.rank(b.change_kind))
                        .then_with(|| a.path.cmp(&b.path))
                });
                ExplorerItems::List(&list.files)
            }
            ExplorerLayout::Tree => {
                tree = FileTree::new(&list.files).sorted_visible(
                    Some(&view.expanded_dirs),
                    view.explorer_sort,
                    false,
                );
                ExplorerItems::Tree(&tree)
            }
        };
        Self::report(
            &view,
            &items,
            page,
            &FileFilter::default(),
            None,
            &ExplorerMeasurement::default(),
        )
    }

    /// Use the attached review's own files and the final layout pass. Never
    /// reopen a possibly newer saved session to answer a live inspection.
    /// # Errors
    /// Returns invalid page limits or indices outside the attached file list.
    pub fn live(
        view: &ViewShowReport,
        items: &ExplorerItems<'_>,
        page: ExplorerPage,
        filter: &FileFilter,
        window_id: &WindowId,
        measurement: &ExplorerMeasurement,
    ) -> Result<ExplorerRowsReport, OperationError> {
        page.validate()?;
        Self::report(view, items, page, filter, Some(window_id), measurement)
    }

    fn report(
        view: &ViewShowReport,
        items: &ExplorerItems<'_>,
        page: ExplorerPage,
        filter: &FileFilter,
        window_id: Option<&WindowId>,
        measurement: &ExplorerMeasurement,
    ) -> Result<ExplorerRowsReport, OperationError> {
        let total_rows = items.len();
        let viewport_status = if !view.explorer_visible {
            ViewportStatus::Hidden
        } else if window_id.is_none() {
            ViewportStatus::NoWindow
        } else if total_rows == 0 {
            ViewportStatus::Empty
        } else if measurement.viewport.is_none() {
            ViewportStatus::Clipped
        } else {
            ViewportStatus::Ready
        };
        let ready = viewport_status == ViewportStatus::Ready;
        let range_rows = match page.range {
            ExplorerRange::Expanded => total_rows,
            ExplorerRange::Viewport if ready => measurement.rows.len(),
            ExplorerRange::Viewport => 0,
        };
        let mut visible = measurement.rows.keys().skip(page.offset);
        let mut rows = Vec::new();
        for index in (0..range_rows).skip(page.offset).take(page.limit) {
            let i = match page.range {
                ExplorerRange::Expanded => index,
                ExplorerRange::Viewport => *visible.next().ok_or_else(Self::out_of_bounds)?,
            };
            let item = items.row(i).ok_or_else(Self::out_of_bounds)?;
            rows.push(ExplorerRow {
                number: i + 1,
                selected: !item.is_folder() && view.selected_file.as_ref() == Some(&item.path),
                icon: item.entry.into(),
                focused: ready && measurement.focused == Some(i),
                paint: measurement.rows.get(&i).filter(|_| ready).cloned(),
                item,
            });
        }
        Ok(ExplorerRowsReport {
            session_id: view.session_id.clone(),
            session_revision: view.session_revision,
            view_id: view.view_id.clone(),
            view_revision: view.view_revision,
            provenance: window_id.map_or(StateProvenance::Saved, |id| StateProvenance::Live {
                window_id: id.to_string(),
            }),
            explorer_visible: view.explorer_visible,
            saved_layout: view.explorer_layout,
            layout: match items {
                ExplorerItems::Tree(_) => ExplorerLayout::Tree,
                _ => ExplorerLayout::List,
            },
            filter: filter.clone(),
            selected_file: view.selected_file.clone(),
            explorer_anchor: view.explorer_anchor.clone(),
            viewport_status,
            viewport: measurement.viewport.as_ref().filter(|_| ready).cloned(),
            range: page.range,
            total_rows,
            range_rows,
            offset: page.offset,
            rows,
        })
    }

    fn out_of_bounds() -> OperationError {
        OperationError::invalid("The Explorer changed during inspection. Read the rows again.")
    }
}

/// Clone only the requested page, even for comparisons with thousands of files.
#[derive(Debug)]
pub enum ExplorerItems<'a> {
    List(&'a [ChangedFileReport]),
    Matches(&'a [ChangedFileReport], &'a [usize]),
    Tree(&'a [TreeRow]),
}

impl ExplorerItems<'_> {
    fn len(&self) -> usize {
        match self {
            Self::List(files) => files.len(),
            Self::Matches(_, indices) => indices.len(),
            Self::Tree(rows) => rows.len(),
        }
    }

    fn row(&self, index: usize) -> Option<TreeRow> {
        match self {
            Self::List(files) => files.get(index).map(TreeRow::from),
            Self::Matches(files, indices) => files.get(*indices.get(index)?).map(TreeRow::from),
            Self::Tree(rows) => rows.get(index).cloned(),
        }
    }
}
