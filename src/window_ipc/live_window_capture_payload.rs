use super::LiveWindowSnapshot;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]

pub struct LiveWindowCapturePayload {
    pub snapshot: LiveWindowSnapshot,
    pub png_bytes: Vec<u8>,
}
