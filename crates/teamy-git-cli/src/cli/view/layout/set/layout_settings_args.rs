use crate::domain::LayoutUpdate;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct LayoutSettingsArgs {
    /// Explorer width as a percentage of the window (10 to 50).
    #[facet(args::named)]
    pub explorer_percent: Option<u8>,
    /// Drafts width as a percentage of the window (15 to 50).
    #[facet(args::named)]
    pub drafts_percent: Option<u8>,
    /// Share of the Markdown reading area for source in Both (25 to 75).
    #[facet(args::named)]
    pub source_percent: Option<u8>,
    /// Restore the default proportions of all panes.
    #[facet(args::named, default)]
    pub reset: bool,
}

impl LayoutSettingsArgs {
    /// # Errors
    /// Rejects missing or contradictory options and invalid proportions.
    pub fn update(self) -> eyre::Result<LayoutUpdate> {
        let change = LayoutUpdate {
            explorer_percent: self.explorer_percent,
            drafts_percent: self.drafts_percent,
            source_percent: self.source_percent,
            reset: self.reset,
        };
        change.validate()?;
        Ok(change)
    }
}
