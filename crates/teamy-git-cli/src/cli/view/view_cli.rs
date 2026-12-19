use super::diff::ViewDiffArgs;
use super::drafts::ViewDraftsArgs;
use super::explorer::ViewExplorerArgs;
use super::layout::ViewLayoutArgs;
use super::open::ViewOpenArgs;
use super::render_mode::ViewRenderModeArgs;
use super::select_file::ViewSelectFileArgs;
use super::show::ViewShowArgs;
use super::tab::ViewTabArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Manage independent saved views.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: ViewCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ViewCommand {
    /// Size the Explorer, Drafts and Markdown panes.
    Layout(ViewLayoutArgs),
    /// Choose a saved source layout and unchanged context.
    Diff(ViewDiffArgs),
    /// Cycle or close file tabs without modifying drafts.
    Tab(ViewTabArgs),
    /// Show or hide the saved drafts panel.
    Drafts(ViewDraftsArgs),
    /// Create a named view in a session.
    Open(ViewOpenArgs),
    /// Show saved view settings and revision.
    Show(ViewShowArgs),
    /// Select a changed file in a saved view.
    SelectFile(ViewSelectFileArgs),
    /// Control the file explorer.
    Explorer(ViewExplorerArgs),
    /// Control document rendering.
    RenderMode(ViewRenderModeArgs),
}

impl ViewArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            ViewCommand::Layout(args) => args.invoke(),
            ViewCommand::Diff(args) => args.invoke(),
            ViewCommand::Tab(args) => args.invoke(),
            ViewCommand::Drafts(args) => args.invoke(),
            ViewCommand::Open(args) => args.invoke(),
            ViewCommand::Show(args) => args.invoke(),
            ViewCommand::SelectFile(args) => args.invoke(),
            ViewCommand::Explorer(args) => args.invoke(),
            ViewCommand::RenderMode(args) => args.invoke(),
        }
    }
}
