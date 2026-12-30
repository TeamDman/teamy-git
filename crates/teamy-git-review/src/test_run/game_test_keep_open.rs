use arbitrary::Arbitrary;
use eyre::ensure;
use facet::Facet;

/// Client keep-open policy passed through to `sfm game-test run-client --keep-open`.
#[derive(Arbitrary, Clone, Debug, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum GameTestKeepOpen {
    /// Keep the integrated client open indefinitely after tests pass (`--keep-open`).
    Forever,
    /// Keep the integrated client open for a humantime duration such as `30s` or `5m`.
    Duration(String),
}

impl GameTestKeepOpen {
    /// Parse an optional-value CLI flag (`--keep-open` or `--keep-open=30s`).
    ///
    /// # Errors
    /// Rejects an explicit empty value or control characters.
    pub fn from_cli_flag(raw: Option<Option<String>>) -> eyre::Result<Option<Self>> {
        match raw {
            None => Ok(None),
            Some(None) => Ok(Some(Self::Forever)),
            Some(Some(value)) => {
                let trimmed = value.trim();
                ensure!(
                    !trimmed.is_empty() && !trimmed.chars().any(char::is_control),
                    "--keep-open duration must not be empty or contain control characters"
                );
                Ok(Some(Self::Duration(trimmed.to_owned())))
            }
        }
    }

    /// Render the corresponding `sfm game-test run-client` flag.
    ///
    /// # Errors
    /// Rejects empty or control-character durations.
    pub fn cli_arg(&self) -> eyre::Result<String> {
        match self {
            Self::Forever => Ok("--keep-open".to_owned()),
            Self::Duration(value) => {
                let trimmed = value.trim();
                ensure!(
                    !trimmed.is_empty() && !trimmed.chars().any(char::is_control),
                    "--keep-open duration must not be empty or contain control characters"
                );
                Ok(format!("--keep-open={trimmed}"))
            }
        }
    }
}
