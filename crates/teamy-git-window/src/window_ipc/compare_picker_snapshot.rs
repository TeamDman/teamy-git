use super::CompareMethodsSnapshot;
use super::ReviewIdentity;
use super::VariantSnapshot;
use crate::domain::CompareFilter;
use crate::domain::SessionId;
use crate::operations::ComparedPath;
use crate::operations::DifferenceCounts;
use facet::Facet;

/// A bounded preview of the selected path. Use session compare for pages of matches.
#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct ComparePickerSnapshot {
    pub sessions: Vec<SessionId>,
    pub matching_sessions: Option<usize>,
    pub filter: CompareFilter,
    pub total_paths: Option<usize>,
    #[facet(default)]
    pub differences: DifferenceCounts,
    pub distinct_changes: usize,
    pub reviewed_changes: usize,
    pub matching_paths: usize,
    pub selected: Option<ComparedPath>,
    pub next_unseen: Option<ReviewIdentity>,
    pub targets: Vec<ReviewIdentity>,
    #[facet(default)]
    pub variant_diff: Option<Box<VariantSnapshot>>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub methods: Option<Box<CompareMethodsSnapshot>>,
}
