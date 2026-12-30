use super::browse::FilesBrowseArgs;
use super::checks::FilesChecksArgs;
use super::definitions::FilesDefinitionsArgs;
use super::diff::FilesDiffArgs;
use super::links::FilesLinksArgs;
use super::list::FilesListArgs;
use super::path::FilesPathArgs;
use super::preview::FilesPreviewArgs;
use super::search::FilesSearchArgs;
use super::tree::FilesTreeArgs;
use super::variants::FilesVariantsArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

/// Inspect a pinned comparison.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: FilesCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum FilesCommand {
    /// Resolve a changed file's side, relative path and available folder location.
    Path(FilesPathArgs),
    /// Compare two pinned versions of one changed path.
    Variants(FilesVariantsArgs),
    /// Browse folders and search files at the pinned head.
    Browse(FilesBrowseArgs),
    /// Read a file on head or preview a numbered Markdown reference.
    Preview(FilesPreviewArgs),
    /// List Markdown headings, link labels and destinations on head.
    Links(FilesLinksArgs),
    /// List changed folders and files with line counts and review progress.
    Tree(FilesTreeArgs),
    /// Search literal text across the source rows of filtered files.
    Search(FilesSearchArgs),
    /// List line-specific review questions in the pinned comparison.
    Checks(FilesChecksArgs),
    /// Find exact declarations in changed head files or list a single file’s symbols.
    Definitions(FilesDefinitionsArgs),
    /// List changed files and whether they support draft anchors.
    List(FilesListArgs),
    /// Read old and new lines from a changed file.
    Diff(FilesDiffArgs),
}

impl FilesArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub async fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        match self.command {
            FilesCommand::Path(args) => args.invoke(),
            FilesCommand::Variants(args) => args.invoke(),
            FilesCommand::Browse(args) => args.invoke(),
            FilesCommand::Preview(args) => args.invoke(),
            FilesCommand::Links(args) => args.invoke(),
            FilesCommand::Tree(args) => args.invoke(),
            FilesCommand::Search(args) => args.invoke(),
            FilesCommand::Checks(args) => args.invoke().await,
            FilesCommand::Definitions(args) => args.invoke().await,
            FilesCommand::List(args) => args.invoke(),
            FilesCommand::Diff(args) => args.invoke(cancel),
        }
    }
}
