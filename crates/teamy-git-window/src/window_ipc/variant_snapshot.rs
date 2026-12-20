use super::MethodPickerSnapshot;
use crate::domain::ClassSelection;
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
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub class_selection: Option<ClassSelection>,
    #[facet(default)]
    pub class_truncated: bool,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub method_picker: Option<Box<MethodPickerSnapshot>>,
}
