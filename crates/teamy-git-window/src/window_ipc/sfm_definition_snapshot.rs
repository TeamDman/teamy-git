use super::SfmDefinitionCandidateSnapshot;
use crate::domain::DiffSide;
use facet::Facet;

/// A live SFM definition pane. The source body stays in the reader.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Wire snapshot exposes independent boolean flags from the live SFM definition pane"
)]
pub struct SfmDefinitionSnapshot {
    #[facet(default)]
    pub tab: u64,
    #[facet(default)]
    pub split_tab: Option<u64>,
    #[facet(default)]
    pub kept: bool,
    pub pinned: bool,
    pub side: Option<DiffSide>,
    pub symbol: Option<String>,
    pub path: Option<String>,
    pub line: Option<u64>,
    pub candidate_only: bool,
    pub problem: Option<String>,
    #[facet(default)]
    pub candidates: Vec<SfmDefinitionCandidateSnapshot>,
    #[facet(default)]
    pub selected: Option<usize>,
    #[facet(default)]
    pub rebuilding: bool,
    #[facet(default)]
    pub rebuild_status: Option<String>,
}
