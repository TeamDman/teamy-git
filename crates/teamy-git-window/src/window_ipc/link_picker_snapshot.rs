use super::LinkValidationSnapshot;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct LinkPickerSnapshot {
    pub headings: bool,
    pub match_count: usize,
    pub selected_number: Option<usize>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub validation: Option<LinkValidationSnapshot>,
    pub inspecting_address: bool,
}
