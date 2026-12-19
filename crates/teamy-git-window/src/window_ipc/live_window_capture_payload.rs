use super::LiveWindowSnapshot;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]

pub struct LiveWindowCapturePayload {
    pub snapshot: LiveWindowSnapshot,
    /// The codec sends compressed pixels as a separate length-delimited binary frame.
    #[facet(skip)]
    pub png_bytes: Vec<u8>,
}
