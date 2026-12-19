use super::capture::WindowCaptureArgs;
use super::explorer::WindowExplorerArgs;
use super::list::WindowListArgs;
use super::render_mode::WindowRenderModeArgs;
use super::select_file::WindowSelectFileArgs;
use super::show::WindowShowArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
/// Inspect and control running review windows.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: WindowCommand,
}
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowCommand {
    List(WindowListArgs),
    Show(WindowShowArgs),
    Capture(WindowCaptureArgs),
    SelectFile(WindowSelectFileArgs),
    Explorer(WindowExplorerArgs),
    RenderMode(WindowRenderModeArgs),
}
impl WindowArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            WindowCommand::List(args) => args.invoke().await,
            WindowCommand::Show(args) => args.invoke().await,
            WindowCommand::Capture(args) => args.invoke().await,
            WindowCommand::SelectFile(args) => args.invoke().await,
            WindowCommand::Explorer(args) => args.invoke().await,
            WindowCommand::RenderMode(args) => args.invoke().await,
        }
    }
}
