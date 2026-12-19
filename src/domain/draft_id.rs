use core::fmt;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[facet(transparent)]
pub struct DraftId(String);

impl DraftId {
    /// # Errors
    /// Rejects IDs outside [A-Za-z0-9_-] or 1 to 64 bytes.
    pub fn parse(raw: impl AsRef<str>) -> eyre::Result<Self> {
        super::identifier::validate(raw.as_ref())?;
        Ok(Self(raw.as_ref().to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// # Errors
    /// Fails if the operating system cannot supply randomness.
    pub fn generate() -> eyre::Result<Self> {
        super::identifier::generate("draft-").map(Self)
    }
}

impl fmt::Display for DraftId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.as_str(), f)
    }
}
