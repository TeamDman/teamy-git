use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::domain::WindowId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]

pub struct WindowListEntry {
    pub window_id: WindowId,
    pub pid: u32,
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub session_revision: Revision,
    pub view_revision: Revision,
    pub selected_file: Option<RepoRelativePath>,
    pub explorer_visible: bool,
    pub viewport_width_px: u32,
    pub viewport_height_px: u32,
    pub pixels_per_point: f32,
}

use super::LiveWindowSnapshot;
impl From<LiveWindowSnapshot> for WindowListEntry {
    fn from(s: LiveWindowSnapshot) -> Self {
        Self {
            window_id: s.window_id,
            pid: s.pid,
            session_id: s.session_id,
            view_id: s.view_id,
            session_revision: s.session_revision,
            view_revision: s.view_revision,
            selected_file: s.selected_file,
            explorer_visible: s.explorer_visible,
            viewport_width_px: s.viewport_width_px,
            viewport_height_px: s.viewport_height_px,
            pixels_per_point: s.pixels_per_point,
        }
    }
}
