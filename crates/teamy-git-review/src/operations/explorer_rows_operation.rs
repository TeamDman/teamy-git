use super::ChangedFileReport;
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
        let list = FilesListOperation::execute(
            store,
            FilesListRequest {
                session_id: request.session_id,
            },
        )?;
        let view = ViewShowReport::saved(list.session_revision, view);
        let tree;
        let items = match view.explorer_layout {
            ExplorerLayout::List => Items::List(&list.files),
            ExplorerLayout::Tree => {
                tree = FileTree::new(&list.files).visible(Some(&view.expanded_dirs));
                Items::Tree(&tree)
            }
        };
        Ok(Self::report(&view, &items, page))
    }

    fn report(view: &ViewShowReport, items: &Items<'_>, page: ExplorerPage) -> ExplorerRowsReport {
        let total_rows = items.len();
        let range_rows = match page.range {
            ExplorerRange::Expanded => total_rows,
            ExplorerRange::Viewport => 0,
        };
        let rows = (0..range_rows)
            .skip(page.offset)
            .take(page.limit)
            .map(|i| {
                let item = items.row(i);
                ExplorerRow {
                    number: i + 1,
                    selected: !item.is_folder() && view.selected_file.as_ref() == Some(&item.path),
                    icon: item.entry.into(),
                    focused: false,
                    item,
                }
            })
            .collect();
        ExplorerRowsReport {
            session_id: view.session_id.clone(),
            session_revision: view.session_revision,
            view_id: view.view_id.clone(),
            view_revision: view.view_revision,
            provenance: view.provenance.clone(),
            explorer_visible: view.explorer_visible,
            saved_layout: view.explorer_layout,
            layout: view.explorer_layout,
            filter: FileFilter::default(),
            selected_file: view.selected_file.clone(),
            viewport_status: if view.explorer_visible {
                ViewportStatus::NoWindow
            } else {
                ViewportStatus::Hidden
            },
            range: page.range,
            total_rows,
            range_rows,
            offset: page.offset,
            rows,
        }
    }
}

/// Clone only the requested page, even for comparisons with thousands of files.
enum Items<'a> {
    List(&'a [ChangedFileReport]),
    Tree(&'a [TreeRow]),
}

impl Items<'_> {
    fn len(&self) -> usize {
        match self {
            Self::List(files) => files.len(),
            Self::Tree(rows) => rows.len(),
        }
    }

    fn row(&self, index: usize) -> TreeRow {
        match self {
            Self::List(files) => TreeRow::from(&files[index]),
            Self::Tree(rows) => rows[index].clone(),
        }
    }
}
