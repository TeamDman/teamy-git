use facet::Facet;

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum GitFileMode {
    Regular,
    Executable,
    Symlink,
    Submodule,
}

impl GitFileMode {
    /// Parse a raw 6-digit octal Git tree entry mode (`000000` maps to `None`).
    ///
    /// # Errors
    /// Rejects unrecognized or malformed Git tree modes.
    pub fn parse_raw(raw: &str) -> eyre::Result<Option<Self>> {
        match raw {
            "000000" => Ok(None),
            "100644" => Ok(Some(Self::Regular)),
            "100755" => Ok(Some(Self::Executable)),
            "120000" => Ok(Some(Self::Symlink)),
            "160000" => Ok(Some(Self::Submodule)),
            other => Err(eyre::eyre!("unsupported Git file mode: {other}")),
        }
    }

    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Regular => "Regular file (100644)",
            Self::Executable => "Executable (100755)",
            Self::Symlink => "Symbolic link (120000)",
            Self::Submodule => "Submodule (160000)",
        }
    }

    #[must_use]
    pub const fn is_regular_file(self) -> bool {
        matches!(self, Self::Regular | Self::Executable)
    }
}

#[test]
fn parses_known_git_modes() {
    assert_eq!(GitFileMode::parse_raw("000000").unwrap(), None);
    assert_eq!(
        GitFileMode::parse_raw("100644").unwrap(),
        Some(GitFileMode::Regular)
    );
    assert_eq!(
        GitFileMode::parse_raw("100755").unwrap(),
        Some(GitFileMode::Executable)
    );
    assert_eq!(
        GitFileMode::parse_raw("120000").unwrap(),
        Some(GitFileMode::Symlink)
    );
    assert_eq!(
        GitFileMode::parse_raw("160000").unwrap(),
        Some(GitFileMode::Submodule)
    );
    assert!(GitFileMode::Regular.is_regular_file());
    assert!(!GitFileMode::Submodule.is_regular_file());
    let _ = GitFileMode::parse_raw("040000").unwrap_err();
}
