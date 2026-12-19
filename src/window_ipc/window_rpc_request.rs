use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowRpcRequest {
    Show,
    Capture,
    SelectFile {
        path: RepoRelativePath,
        expected_view_revision: Revision,
    },
    SetExplorerVisible {
        visible: bool,
        expected_view_revision: Revision,
    },
    SetRenderMode {
        render_mode: RenderMode,
        expected_view_revision: Revision,
    },
}
