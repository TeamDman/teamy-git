use crate::domain::DiffLayout;
use crate::domain::DiffUpdate;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct DiffSettingsArgs {
    /// Show all lines together (unified) or align base and head (split).
    #[facet(args::named)]
    pub layout: Option<DiffLayout>,
    /// Keep this many unchanged lines around each change.
    #[facet(args::named)]
    pub context: Option<usize>,
    /// Show the entire file again.
    #[facet(args::named, default)]
    pub full: bool,
}

impl DiffSettingsArgs {
    /// # Errors
    /// Rejects missing or contradictory source settings.
    pub fn update(self) -> eyre::Result<DiffUpdate> {
        let change = DiffUpdate {
            layout: self.layout,
            context: self.context,
            full: self.full,
        };
        change.validate()?;
        Ok(change)
    }
}
