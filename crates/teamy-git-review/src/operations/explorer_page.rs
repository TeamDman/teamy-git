use super::OperationError;
use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ExplorerRange {
    /// All rows reachable by scrolling, after filtering and collapsing folders.
    #[default]
    Expanded,
    /// Just the rows that intersect a live Explorer's scroll area.
    Viewport,
}

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
pub struct ExplorerPage {
    pub range: ExplorerRange,
    pub offset: usize,
    pub limit: usize,
}

impl ExplorerPage {
    /// # Errors
    /// Rejects a zero or oversized page before loading a comparison.
    pub fn validate(self) -> Result<(), OperationError> {
        if !(1..=1000).contains(&self.limit) {
            return Err(OperationError::invalid("Choose a limit from 1 to 1000."));
        }
        Ok(())
    }
}
