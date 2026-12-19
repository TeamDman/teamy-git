use super::set::ViewRenderModeSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Control document rendering.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewRenderModeArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: ViewRenderModeCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ViewRenderModeCommand {
    /// Choose how to display documents.
    Set(ViewRenderModeSetArgs),
}

impl ViewRenderModeArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            ViewRenderModeCommand::Set(args) => args.invoke(),
        }
    }
}
