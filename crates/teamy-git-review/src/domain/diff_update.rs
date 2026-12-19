use super::DiffLayout;
use super::DiffSettings;
use facet::Facet;

/// An omitted setting preserves that part of the current presentation.
#[derive(Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
pub struct DiffUpdate {
    pub layout: Option<DiffLayout>,
    pub context: Option<usize>,
    pub full: bool,
}

impl DiffUpdate {
    /// # Errors
    /// Requires a setting and rejects conflicting context options.
    pub fn validate(&self) -> eyre::Result<()> {
        eyre::ensure!(
            self.layout.is_some() || self.context.is_some() || self.full,
            "Choose --layout, --context or --full."
        );
        eyre::ensure!(
            !self.full || self.context.is_none(),
            "Choose either --context or --full."
        );
        Ok(())
    }
    pub(crate) fn apply(self, settings: &mut DiffSettings) {
        if let Some(layout) = self.layout {
            settings.layout = layout;
        }
        if self.full || self.context.is_some() {
            settings.context = self.context;
        }
    }
}
