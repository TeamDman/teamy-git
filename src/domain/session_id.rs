use core::fmt;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[facet(transparent)]
pub struct SessionId(String);

impl SessionId {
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
        super::identifier::generate("sess-").map(Self)
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.as_str(), f)
    }
}

#[test]
fn id_boundary() {
    for raw in [
        "",
        ".",
        "..",
        "a/b",
        "a\\b",
        "é",
        "con",
        "NUL",
        "com1",
        &"a".repeat(65),
    ] {
        let _ = SessionId::parse(raw).unwrap_err();
    }
    let generated = SessionId::generate().unwrap();
    assert_eq!(generated.as_str().strip_prefix("sess-").unwrap().len(), 32);
    assert_eq!(SessionId::parse(generated.as_str()).unwrap(), generated);
}
