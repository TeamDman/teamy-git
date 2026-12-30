use super::get::ZoomGetArgs;
use super::r#in::ZoomInArgs;
use super::out::ZoomOutArgs;
use super::reset::ZoomResetArgs;
use super::set::ZoomSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ZoomArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: ZoomCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ZoomCommand {
    /// Read the current content font size in logical points.
    Get(ZoomGetArgs),
    /// Increase the content font size by one point.
    In(ZoomInArgs),
    /// Decrease the content font size by one point.
    Out(ZoomOutArgs),
    /// Set the content font size to 8–40 logical points.
    Set(ZoomSetArgs),
    /// Restore the built-in content font size.
    Reset(ZoomResetArgs),
}

impl ZoomArgs {
    /// # Errors
    /// Returns argument, validation, and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            ZoomCommand::Get(args) => args.invoke(),
            ZoomCommand::In(args) => args.invoke(),
            ZoomCommand::Out(args) => args.invoke(),
            ZoomCommand::Set(args) => args.invoke(),
            ZoomCommand::Reset(args) => args.invoke(),
        }
    }
}
