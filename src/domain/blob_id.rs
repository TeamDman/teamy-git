use core::fmt;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[facet(transparent)]
pub struct BlobId(String);

impl BlobId {
    /// # Errors
    /// Rejects anything except 40 or 64 hexadecimal digits.
    pub fn parse(raw: impl AsRef<str>) -> eyre::Result<Self> {
        Ok(Self(super::GitObjectId::parse(raw)?.to_string()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn short(&self) -> &str {
        self.0.get(..12).unwrap_or(&self.0)
    }
}

impl fmt::Display for BlobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.as_str(), f)
    }
}
