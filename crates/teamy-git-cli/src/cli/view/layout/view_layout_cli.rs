use super::set::ViewLayoutSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Control the sizes of the reading panes.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewLayoutArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: ViewLayoutCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ViewLayoutCommand {
    /// Set or reset the preferred pane sizes.
    Set(ViewLayoutSetArgs),
}

impl ViewLayoutArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            ViewLayoutCommand::Set(args) => args.invoke(),
        }
    }
}
