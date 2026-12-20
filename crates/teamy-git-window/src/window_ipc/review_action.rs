use super::EditorAction;
use super::FindAction;
use crate::domain::ClassSelection;
use crate::domain::DiffUpdate;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerFocus;
use crate::domain::FileFilter;
use crate::domain::LayoutUpdate;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::Revision;
use crate::domain::SourceTarget;
use crate::domain::TabAction;
use facet::Facet;

/// Only dispatched to the visible review. A launcher cannot act on a hidden view.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ReviewAction {
    Editor(EditorAction),
    Mark {
        paths: Vec<RepoRelativePath>,
        status: ReviewStatus,
        expected_session_revision: Revision,
    },
    Tab {
        action: TabAction,
        expected_view_revision: Revision,
    },
    Navigate {
        forward: bool,
        expected_view_revision: Revision,
    },
    Jump(SourceTarget),
    RevealSource {
        target: SourceTarget,
        expected_view_revision: Revision,
    },
    SetLayout {
        update: LayoutUpdate,
        expected_view_revision: Revision,
    },
    SetDiff {
        update: DiffUpdate,
        expected_view_revision: Revision,
    },
    ExpandDiff {
        head_line: usize,
    },
    Class {
        selection: ClassSelection,
        expected_view_revision: Revision,
    },
    Filter(FileFilter),
    Find(FindAction),
    Step {
        forward: bool,
        expected_view_revision: Revision,
    },
    SelectFile {
        path: RepoRelativePath,
        expected_view_revision: Revision,
    },
    FocusExplorer {
        focus: ExplorerFocus,
        expected_view_revision: Revision,
    },
    Explorer {
        action: ExplorerAction,
        expected_view_revision: Revision,
    },
    SetExplorerVisible {
        visible: bool,
        expected_view_revision: Revision,
    },
    SetDraftsVisible {
        visible: bool,
        expected_view_revision: Revision,
    },
    SetRenderMode {
        render_mode: RenderMode,
        expected_view_revision: Revision,
    },
}
