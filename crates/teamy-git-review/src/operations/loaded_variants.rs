use super::VariantSummary;
use crate::document::SourceDiff;
use crate::domain::ClassDisplay;

/// Keep the full listing and method table local to the reader. A window
/// snapshot needs the comparison summary and current selection only.
#[derive(Debug)]
pub struct LoadedVariants {
    pub summary: VariantSummary,
    pub diff: SourceDiff,
    pub class: Option<Box<ClassDisplay>>,
}
