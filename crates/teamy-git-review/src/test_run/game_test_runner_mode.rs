use arbitrary::Arbitrary;
use facet::Facet;

/// Runner mode for executing SFM `GameTests`.
#[derive(Arbitrary, Clone, Copy, Debug, Default, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum GameTestRunnerMode {
    /// Run SFM `GameTests` in the headless dedicated game-test server (`sfm game-test run-server`).
    #[default]
    Server,
    /// Run SFM `GameTests` in an integrated Minecraft client (`sfm game-test run-client`).
    Client,
}

impl GameTestRunnerMode {
    /// Return the corresponding `sfm game-test` subcommand name.
    #[must_use]
    pub const fn subcommand(self) -> &'static str {
        match self {
            Self::Server => "run-server",
            Self::Client => "run-client",
        }
    }

    /// Return a short human-readable mode label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Server => "Server (headless)",
            Self::Client => "Client",
        }
    }
}
