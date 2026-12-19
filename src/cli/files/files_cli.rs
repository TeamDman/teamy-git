use super::diff::FilesDiffArgs;
use super::list::FilesListArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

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
    /// List changed files and whether they support draft anchors.
    List(FilesListArgs),
    /// Read old and new lines from a changed file.
    Diff(FilesDiffArgs),
}

impl FilesArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            FilesCommand::List(args) => args.invoke(),
            FilesCommand::Diff(args) => args.invoke(),
        }
    }
}
