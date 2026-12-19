use super::LauncherOptions;
use super::ReviewAction;
use crate::domain::SessionId;
use crate::domain::ViewId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowRpcRequest {
    Show,
    Capture,
    Attach {
        session_id: SessionId,
        view_id: Option<ViewId>,
    },
    Launcher(LauncherOptions),
    Review(ReviewAction),
}
