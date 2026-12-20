use crate::domain::MethodCoverage;
use crate::operations::ComparedMethod;
use facet::Facet;

/// Send one exact method and its occurrences. The complete report is
/// available separately through session methods.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct CompareMethodsSnapshot {
    pub query: String,
    pub coverage: Option<MethodCoverage>,
    pub changed_classes: usize,
    pub method_changes: usize,
    pub total_methods: usize,
    pub every_count: usize,
    pub matching_methods: usize,
    pub selected: Option<ComparedMethod>,
}
