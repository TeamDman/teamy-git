use super::DiffLayout;
use super::DiffSettings;
use super::EolMode;
use super::WordWrap;
use facet::Facet;

/// An omitted setting preserves that part of the current presentation.
#[derive(Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
pub struct DiffUpdate {
    pub layout: Option<DiffLayout>,
    pub context: Option<usize>,
    pub full: bool,
    #[facet(default)]
    pub wrap: Option<WordWrap>,
    #[facet(default)]
    pub eol: Option<EolMode>,
}

impl DiffUpdate {
    /// # Errors
    /// Requires a setting and rejects conflicting context options.
    pub fn validate(&self) -> eyre::Result<()> {
        eyre::ensure!(
            self.layout.is_some()
                || self.context.is_some()
                || self.full
                || self.wrap.is_some()
                || self.eol.is_some(),
            "Choose --layout, --wrap, --eol, --context or --full."
        );
        eyre::ensure!(
            !self.full || self.context.is_none(),
            "Choose either --context or --full."
        );
        Ok(())
    }
    /// Apply a validated update. Check `validate` first for user-supplied settings.
    pub fn apply(self, settings: &mut DiffSettings) {
        if let Some(layout) = self.layout {
            settings.layout = layout;
        }
        if let Some(wrap) = self.wrap {
            settings.wrap = wrap;
        }
        if let Some(eol) = self.eol {
            settings.eol = eol;
        }
        if self.full || self.context.is_some() {
            settings.context = self.context;
        }
    }
}
