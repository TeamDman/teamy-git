use crate::domain::ClassView;
use crate::domain::MethodEvidence;
use facet::Facet;

/// Numbers refer to class.methods in the files diff report and stay
/// stable across filters. Only the selected entry crosses IPC.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct MethodPickerSnapshot {
    pub target_view: ClassView,
    pub total_count: usize,
    pub visible_count: usize,
    pub selected_number: Option<usize>,
    pub selected: Option<MethodEvidence>,
}
