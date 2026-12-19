use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::domain::WindowId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]

pub struct WindowCaptureReport {
    pub window_id: WindowId,
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub session_revision: Revision,
    pub view_revision: Revision,
    pub provenance: StateProvenance,
    pub width_px: u32,
    pub height_px: u32,
    pub pixels_per_point: f32,
    pub output_path: String,
    pub sha256: String,
    pub byte_len: usize,
}
