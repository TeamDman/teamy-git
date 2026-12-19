use super::folders::ReviewFoldersArgs;
use super::gui::ReviewGuiArgs;
use super::open::ReviewOpenArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Manage pinned reviews.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: ReviewCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ReviewCommand {
    /// Create a saved session and view without opening a window.
    Open(ReviewOpenArgs),
    /// Compare two folders and preserve the changed files under Teamy Git home.
    Folders(ReviewFoldersArgs),
    /// Open a saved review view in a native window.
    Gui(ReviewGuiArgs),
}

impl ReviewArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            ReviewCommand::Open(args) => args.invoke(),
            ReviewCommand::Folders(args) => args.invoke(),
            ReviewCommand::Gui(args) => args.invoke(),
        }
    }
}
