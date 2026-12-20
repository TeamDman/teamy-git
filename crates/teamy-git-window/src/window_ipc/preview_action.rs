use crate::domain::DiffSide;
use crate::domain::LineRange;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::WordWrap;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum PreviewAction {
    Open {
        #[facet(default)]
        side: DiffSide,
        path: RepoRelativePath,
        lines: Option<LineRange>,
        expected_view_revision: Revision,
    },
    SetMode(RenderMode),
    SetSourcePercent(u8),
    SetWrap(WordWrap),
    GoTo(LineRange),
    Reveal,
    Dismiss,
}
