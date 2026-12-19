use arbitrary::Arbitrary;
use facet::Facet;

/// How source lines are compared. The pinned text and every byte offset
/// always refer to the original blobs, regardless of this setting.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum EolMode {
    /// Match the complete bytes of each line.
    #[default]
    Exact,
    /// Treat CRLF and LF terminators as equal. Preserve missing final newlines,
    /// solitary carriage returns and all other whitespace.
    IgnoreCrlf,
}

impl EolMode {
    #[must_use]
    pub const fn is_exact(&self) -> bool {
        matches!(self, Self::Exact)
    }
}
