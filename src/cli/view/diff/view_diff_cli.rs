use super::set::ViewDiffSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Control source diff presentation.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewDiffArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: ViewDiffCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ViewDiffCommand {
    /// Choose the source layout or unchanged context.
    Set(ViewDiffSetArgs),
}

impl ViewDiffArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            ViewDiffCommand::Set(args) => args.invoke(),
        }
    }
}
