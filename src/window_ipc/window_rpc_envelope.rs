use super::WindowRpcRequest;
use crate::domain::WindowId;
use core::fmt;
use facet::Facet;

#[derive(Clone, Facet, PartialEq, Eq)]
#[facet(deny_unknown_fields)]
pub struct WindowRpcEnvelope {
    pub protocol_version: u32,
    pub window_id: WindowId,
    pub auth_token: String,
    pub request: WindowRpcRequest,
}
impl fmt::Debug for WindowRpcEnvelope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowRpcEnvelope")
            .field("protocol_version", &self.protocol_version)
            .field("window_id", &self.window_id)
            .field("auth_token", &"<redacted>")
            .field("request", &self.request)
            .finish()
    }
}
