use crate::domain::DiffSettings;
use crate::domain::SourcePosition;
use crate::operations::VariantSummary;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct VariantSnapshot {
    #[facet(flatten)]
    pub summary: VariantSummary,
    pub same_entry: bool,
    pub settings: DiffSettings,
    pub position: SourcePosition,
    pub hidden_lines: usize,
}
