use super::LiveWindowCapturePayload;
use super::LiveWindowSnapshot;
use super::WindowRpcErrorKind;
use crate::domain::WindowId;
use crate::operations::ExplorerRowsReport;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowRpcResponse {
    Snapshot(LiveWindowSnapshot),
    Capture(LiveWindowCapturePayload),
    ExplorerRows {
        window_id: WindowId,
        pid: u32,
        report: Box<ExplorerRowsReport>,
    },
    Error {
        kind: WindowRpcErrorKind,
        message: String,
        expected_revision: Option<u64>,
        actual_revision: Option<u64>,
    },
}

impl WindowRpcResponse {
    pub fn error(kind: WindowRpcErrorKind, message: impl Into<String>) -> Self {
        Self::Error {
            kind,
            message: message.into(),
            expected_revision: None,
            actual_revision: None,
        }
    }
}
