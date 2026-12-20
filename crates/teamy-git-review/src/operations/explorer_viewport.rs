use crate::domain::RepoRelativePath;
use facet::Facet;
use std::collections::BTreeMap;

/// Physical pixels in the captured client area. Right and bottom are exclusive.
/// A row's full rectangle can extend beyond the clip.
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
pub struct ExplorerBounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct RowPaint {
    pub bounds: ExplorerBounds,
    pub visible_bounds: ExplorerBounds,
    pub display_label: String,
    pub parent_label: Option<String>,
    pub badge: Option<String>,
}

#[derive(Clone, Debug, Facet, PartialEq)]
pub struct ExplorerViewport {
    pub frame: u64,
    pub pixels_per_point: f32,
    pub clip: ExplorerBounds,
    /// The first intersecting row, including a partially visible row.
    pub first_path: RepoRelativePath,
    pub first_is_folder: bool,
    pub first_number: usize,
    pub last_number: usize,
}

/// Measurements are kept only for the pass requested by a live client.
/// Keys are zero-based indices in the expanded sequence.
#[derive(Debug, Default)]
pub struct ExplorerMeasurement {
    pub viewport: Option<ExplorerViewport>,
    pub rows: BTreeMap<usize, RowPaint>,
    pub focused: Option<usize>,
}
