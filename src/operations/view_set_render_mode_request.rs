use crate::domain::RenderMode;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewSetRenderModeRequest {
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub render_mode: RenderMode,
    pub expected_revision: Revision,
}
