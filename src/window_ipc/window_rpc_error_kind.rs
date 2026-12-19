use facet::Facet;

#[derive(Clone, Debug, Copy, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowRpcErrorKind {
    Unauthorized,
    ProtocolMismatch,
    WindowMismatch,
    RevisionConflict,
    NoReviewAttached,
    NotFound,
    InvalidInput,
    CaptureUnavailable,
    Internal,
}
