use facet::Facet;

/// Percentages refer to the whole window for the side panels, and to
/// the document area for the source and Markdown divider.
#[derive(Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
pub struct LayoutUpdate {
    pub explorer_percent: Option<u8>,
    pub drafts_percent: Option<u8>,
    pub source_percent: Option<u8>,
    pub reset: bool,
}

impl LayoutUpdate {
    /// # Errors
    /// Requires at least one option and keeps the input inside the supported ranges.
    pub fn validate(&self) -> eyre::Result<()> {
        let sized = self.explorer_percent.is_some()
            || self.drafts_percent.is_some()
            || self.source_percent.is_some();
        eyre::ensure!(
            sized || self.reset,
            "Choose --explorer-percent, --drafts-percent, --source-percent or --reset."
        );
        eyre::ensure!(!sized || !self.reset, "Use --reset on its own.");
        if let Some(explorer) = self.explorer_percent {
            eyre::ensure!(
                (10..=50).contains(&explorer),
                "Explorer width must be 10 to 50 percent."
            );
        }
        if let Some(drafts) = self.drafts_percent {
            eyre::ensure!(
                (15..=50).contains(&drafts),
                "Drafts width must be 15 to 50 percent."
            );
        }
        if let Some(source) = self.source_percent {
            Self::validate_source(source)?;
        }
        Ok(())
    }

    /// # Errors
    /// Reject an unreadable source or preview share.
    pub fn validate_source(percent: u8) -> eyre::Result<()> {
        eyre::ensure!(
            (25..=75).contains(&percent),
            "The source pane must use 25 to 75 percent."
        );
        Ok(())
    }
}
