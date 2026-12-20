use super::ExplorerRange;
use super::ExplorerViewport;
use super::RowPaint;
use super::TreeEntry;
use super::TreeRow;
use crate::domain::ExplorerAnchor;
use crate::domain::ExplorerLayout;
use crate::domain::FileChangeKind;
use crate::domain::FileFilter;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use facet::Facet;

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ExplorerIcon {
    FolderOpen,
    FolderClosed,
    Added,
    Deleted,
    Modified,
    Renamed,
}

impl From<TreeEntry> for ExplorerIcon {
    fn from(entry: TreeEntry) -> Self {
        match entry {
            TreeEntry::Folder { expanded: true } => Self::FolderOpen,
            TreeEntry::Folder { expanded: false } => Self::FolderClosed,
            TreeEntry::File { change_kind } => match change_kind {
                FileChangeKind::Added => Self::Added,
                FileChangeKind::Deleted => Self::Deleted,
                FileChangeKind::Modified => Self::Modified,
                FileChangeKind::Renamed => Self::Renamed,
            },
        }
    }
}

/// A file and a directory can have the same path across a type change.
/// Use (kind, path) as the stable identity across expansions and filters.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ExplorerRow {
    /// One-based position in the expanded sequence, including earlier pages.
    pub number: usize,
    #[facet(flatten)]
    pub item: TreeRow,
    pub icon: ExplorerIcon,
    pub selected: bool,
    pub focused: bool,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub paint: Option<RowPaint>,
}

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ViewportStatus {
    NoWindow,
    Hidden,
    Empty,
    Clipped,
    Ready,
}

#[derive(Clone, Debug, Facet, PartialEq)]
pub struct ExplorerRowsReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub view_id: ViewId,
    pub view_revision: Revision,
    pub provenance: StateProvenance,
    pub explorer_visible: bool,
    pub saved_layout: ExplorerLayout,
    /// Filters temporarily present the matches as a flat list.
    pub layout: ExplorerLayout,
    pub filter: FileFilter,
    pub selected_file: Option<RepoRelativePath>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub explorer_anchor: Option<ExplorerAnchor>,
    pub viewport_status: ViewportStatus,
    pub viewport: Option<ExplorerViewport>,
    pub range: ExplorerRange,
    pub total_rows: usize,
    pub range_rows: usize,
    pub offset: usize,
    pub rows: Vec<ExplorerRow>,
}
