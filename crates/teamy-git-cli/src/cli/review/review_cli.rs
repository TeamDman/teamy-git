use super::batch::ReviewBatchArgs;
use super::folders::ReviewFoldersArgs;
use super::github::ReviewGithubArgs;
use super::gui::ReviewGuiArgs;
use super::jars::ReviewJarsArgs;
use super::open::ReviewOpenArgs;
use super::pairs::ReviewPairsArgs;
use crate::CliHost;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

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
    /// Compare ZIP entries, resources and JVM methods in two local JARs.
    Jars(ReviewJarsArgs),
    /// Pin matching folder pairs as separate reviews and reuse identical batch snapshots.
    Batch(ReviewBatchArgs),
    /// List matching child directories and shared src folders without opening a review.
    Pairs(ReviewPairsArgs),
    /// Pin a public GitHub pull request in an app-owned snapshot.
    Github(ReviewGithubArgs),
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
    pub async fn invoke(
        self,
        cancel: &CancellationScope,
        host: &CliHost,
    ) -> eyre::Result<CliOutput> {
        match self.command {
            ReviewCommand::Jars(args) => args.invoke(cancel),
            ReviewCommand::Batch(args) => args.invoke(cancel),
            ReviewCommand::Pairs(args) => args.invoke(),
            ReviewCommand::Github(args) => args.invoke(cancel).await,
            ReviewCommand::Open(args) => args.invoke(),
            ReviewCommand::Folders(args) => args.invoke(cancel),
            ReviewCommand::Gui(args) => args.invoke(host),
        }
    }
}
