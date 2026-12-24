use super::archive::SessionArchiveArgs;
use super::compare::SessionCompareArgs;
use super::list::SessionListArgs;
use super::mark::SessionMarkArgs;
use super::methods::SessionMethodsArgs;
use super::show::SessionShowArgs;
use super::update_comparison::SessionUpdateComparisonArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Manage saved review sessions.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SessionArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: SessionCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum SessionCommand {
    /// Compare changes to exact JVM methods across saved JAR reviews.
    Methods(SessionMethodsArgs),
    /// Group identical changes across saved reviews and find paths with different versions.
    Compare(SessionCompareArgs),
    /// Mark changed paths reviewed or pending in a pinned session.
    Mark(SessionMarkArgs),
    /// List saved sessions and draft counts.
    List(SessionListArgs),
    /// Show the comparison, views and draft summaries.
    Show(SessionShowArgs),
    /// Archive a review in the launcher, or restore it with --restore.
    Archive(SessionArchiveArgs),
    /// Change the pinned comparison and retain existing drafts.
    UpdateComparison(SessionUpdateComparisonArgs),
}

impl SessionArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            SessionCommand::Methods(args) => args.invoke(),
            SessionCommand::Compare(args) => args.invoke(),
            SessionCommand::Mark(args) => args.invoke(),
            SessionCommand::List(args) => args.invoke(),
            SessionCommand::Show(args) => args.invoke(),
            SessionCommand::Archive(args) => args.invoke(),
            SessionCommand::UpdateComparison(args) => args.invoke(),
        }
    }
}
