use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct LinkPickerSnapshot {
    pub headings: bool,
    pub match_count: usize,
    pub selected_number: Option<usize>,
    pub inspecting_address: bool,
}
