use super::VariantSummary;
use crate::domain::ClassDisplay;
use crate::domain::DiffLine;
use crate::domain::DiffRow;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesVariantsReport {
    #[facet(flatten)]
    pub summary: VariantSummary,
    pub same_entry: bool,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub class: Option<Box<ClassDisplay>>,
    pub lines: Vec<DiffLine>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub split_rows: Option<Vec<DiffRow>>,
    pub provenance: StateProvenance,
}
