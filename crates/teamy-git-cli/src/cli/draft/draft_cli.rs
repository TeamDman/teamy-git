use super::create::DraftCreateArgs;
use super::delete::DraftDeleteArgs;
use super::export::DraftExportArgs;
use super::get::DraftGetArgs;
use super::list::DraftListArgs;
use super::update::DraftUpdateArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Manage private local drafts.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct DraftArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: DraftCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DraftCommand {
    /// Export saved private comments as Markdown without publishing.
    Export(DraftExportArgs),
    /// List draft summaries without private text.
    List(DraftListArgs),
    /// Anchor a draft to a pinned blob using exactly one body source.
    Create(DraftCreateArgs),
    /// Replace a draft body using exactly one body source.
    Update(DraftUpdateArgs),
    /// Remove a local draft.
    Delete(DraftDeleteArgs),
    /// Reveal a private draft body and its full source anchor.
    Get(DraftGetArgs),
}

impl DraftArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            DraftCommand::Export(args) => args.invoke(),
            DraftCommand::List(args) => args.invoke(),
            DraftCommand::Create(args) => args.invoke(),
            DraftCommand::Update(args) => args.invoke(),
            DraftCommand::Delete(args) => args.invoke(),
            DraftCommand::Get(args) => args.invoke(),
        }
    }
}
