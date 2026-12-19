use core::fmt;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[facet(transparent)]
pub struct GitObjectId(String);

impl GitObjectId {
    /// # Errors
    /// Rejects anything except 40 or 64 hexadecimal digits.
    pub fn parse(raw: impl AsRef<str>) -> eyre::Result<Self> {
        let raw = raw.as_ref();
        eyre::ensure!(
            matches!(raw.len(), 40 | 64) && raw.bytes().all(|b| b.is_ascii_hexdigit()),
            "invalid Git object ID"
        );
        Ok(Self(raw.to_ascii_lowercase()))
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

impl fmt::Display for GitObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.as_str(), f)
    }
}

#[test]
fn string_wire_format() {
    for len in [40, 64] {
        let id = GitObjectId::parse("A".repeat(len)).unwrap();
        let json = facet_json::to_string(&id).unwrap();
        assert_eq!(json, format!("\"{}\"", "a".repeat(len)));
        assert_eq!(facet_json::from_str::<GitObjectId>(&json).unwrap(), id);
    }
    let _ = GitObjectId::parse("x".repeat(40)).unwrap_err();
}
