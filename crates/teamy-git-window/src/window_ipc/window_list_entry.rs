use super::WindowDisplay;
use super::WindowState;
use crate::domain::RepoRelativePath;
use crate::domain::WindowId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]

pub struct WindowListEntry {
    pub window_id: WindowId,
    #[facet(default)]
    pub display: WindowDisplay,
    pub pid: u32,
    #[facet(flatten)]
    pub state: WindowState,
    pub selected_file: Option<RepoRelativePath>,
    pub explorer_visible: bool,
    pub drafts_visible: bool,
    pub viewport_width_px: u32,
    pub viewport_height_px: u32,
    pub pixels_per_point: f32,
}

use super::LiveWindowSnapshot;
impl From<LiveWindowSnapshot> for WindowListEntry {
    fn from(s: LiveWindowSnapshot) -> Self {
        Self {
            window_id: s.window_id,
            display: s.display,
            pid: s.pid,
            state: s.state,
            selected_file: s.selected_file,
            explorer_visible: s.explorer_visible,
            drafts_visible: s.drafts_visible,
            viewport_width_px: s.viewport_width_px,
            viewport_height_px: s.viewport_height_px,
            pixels_per_point: s.pixels_per_point,
        }
    }
}
