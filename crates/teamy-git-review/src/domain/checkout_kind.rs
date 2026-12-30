use facet::Facet;
use std::fmt;

/// Distinguishes a primary Git checkout from a linked worktree sharing a common Git directory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum CheckoutKind {
    /// Primary repository checkout owning its `.git` directory.
    #[default]
    Main,
    /// Linked worktree whose `.git` file points into another checkout's common directory.
    LinkedWorktree,
}

impl CheckoutKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::LinkedWorktree => "worktree",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Main => "Main checkout",
            Self::LinkedWorktree => "Linked worktree",
        }
    }
}

impl fmt::Display for CheckoutKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
