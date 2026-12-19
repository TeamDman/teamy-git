use super::WindowDisplay;
use super::WindowState;
use crate::domain::StateProvenance;
use crate::domain::WindowId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]

pub struct WindowCaptureReport {
    pub window_id: WindowId,
    #[facet(default)]
    pub display: WindowDisplay,
    #[facet(flatten)]
    pub state: WindowState,
    pub provenance: StateProvenance,
    pub width_px: u32,
    pub height_px: u32,
    pub pixels_per_point: f32,
    pub output_path: String,
    pub sha256: String,
    pub byte_len: usize,
}
