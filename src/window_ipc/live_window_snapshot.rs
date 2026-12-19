use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::domain::WindowId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]

pub struct LiveWindowSnapshot {
    pub window_id: WindowId,
    pub pid: u32,
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub session_revision: Revision,
    pub view_revision: Revision,
    pub provenance: StateProvenance,
    pub explorer_visible: bool,
    pub selected_file: Option<RepoRelativePath>,
    pub open_tabs: Vec<RepoRelativePath>,
    pub render_mode: RenderMode,
    pub viewport_width_px: u32,
    pub viewport_height_px: u32,
    pub pixels_per_point: f32,
    pub dirty_draft_editor: bool,
}
