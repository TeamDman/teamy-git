use super::attach::WindowAttachArgs;
use super::browse::WindowBrowseArgs;
use super::capture::WindowCaptureArgs;
use super::checks::WindowChecksArgs;
use super::choices::WindowChoicesArgs;
use super::class::WindowClassArgs;
use super::close::WindowCloseArgs;
use super::commands::WindowCommandsArgs;
use super::comment::WindowCommentArgs;
use super::compare::WindowCompareArgs;
use super::compare_methods::WindowCompareMethodsArgs;
use super::definition::WindowDefinitionArgs;
use super::diff::WindowDiffArgs;
use super::drafts::WindowDraftsArgs;
use super::editor::WindowEditorArgs;
use super::explorer::WindowExplorerArgs;
use super::export::WindowExportArgs;
use super::filter::WindowFilterArgs;
use super::find::WindowFindArgs;
use super::jump::WindowJumpArgs;
use super::launcher::WindowLauncherArgs;
use super::layout::WindowLayoutArgs;
use super::links::WindowLinksArgs;
use super::list::WindowListArgs;
use super::mark::WindowMarkArgs;
use super::methods::WindowMethodsArgs;
use super::navigate::WindowNavigateArgs;
use super::preview::WindowPreviewArgs;
use super::rails::WindowRailsArgs;
use super::reload::WindowReloadArgs;
use super::render_mode::WindowRenderModeArgs;
use super::resize::WindowResizeArgs;
use super::revisions::WindowRevisionsArgs;
use super::search::WindowSearchArgs;
use super::select_file::WindowSelectFileArgs;
use super::show::WindowShowArgs;
use super::step::WindowStepArgs;
use super::submit::WindowSubmitArgs;
use super::tab::WindowTabArgs;
use super::variants::WindowVariantsArgs;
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
    /// Explore changes to a selected class across JAR reviews in this window.
    CompareMethods(WindowCompareMethodsArgs),
    /// Find changed methods in the selected JVM class by name, descriptor or change type.
    Methods(WindowMethodsArgs),
    /// Inspect a changed JVM class or select one changed method by name and descriptor.
    Class(WindowClassArgs),
    /// Inspect two versions in the active comparison.
    Variants(WindowVariantsArgs),
    /// Size the Explorer, Drafts and Markdown panes.
    Layout(WindowLayoutArgs),
    /// Preview or copy saved review drafts as Markdown in this window.
    Export(WindowExportArgs),
    /// Search the pinned tree and preview files without changing the review.
    Browse(WindowBrowseArgs),
    /// Preview a file at the review head and control the reference display.
    Preview(WindowPreviewArgs),
    /// Search headings or follow rendered Markdown links.
    Links(WindowLinksArgs),
    /// Control live source layout and unchanged context.
    Diff(WindowDiffArgs),
    /// Compare saved reviews in this window or open a selected version.
    Compare(WindowCompareArgs),
    /// Refresh recent reviews or reload the attached session and view from disk.
    Reload(WindowReloadArgs),
    /// Show and filter the command palette for the current screen, or dismiss it.
    Commands(WindowCommandsArgs),
    /// Search filtered files and open a source occurrence in this window.
    Search(WindowSearchArgs),
    /// Find literal text in the current source diff or rendered Markdown.
    Find(WindowFindArgs),
    /// Inspect checks for the current file filters or jump to a numbered result.
    Checks(WindowChecksArgs),
    /// Return to an earlier file or source line, or go forward again.
    Navigate(WindowNavigateArgs),
    /// Look up an exact declaration, browse the current outline or jump to a result.
    Definition(WindowDefinitionArgs),
    /// Select the next or previous file matching this window’s filters.
    Step(WindowStepArgs),
    /// Mark changed paths reviewed or pending in a pinned session.
    Mark(WindowMarkArgs),
    /// Close this window or respond to its unsaved draft prompt.
    Close(WindowCloseArgs),
    /// Save, discard or reload the exact edit shown in a live review.
    Editor(WindowEditorArgs),
    /// Open a draft on the selected source bytes or an existing local comment.
    Comment(WindowCommentArgs),
    /// Open the visible launcher form in this window and wait for the review.
    Submit(WindowSubmitArgs),
    /// Cycle or close file tabs without modifying drafts.
    Tab(WindowTabArgs),
    /// Resize the live window in logical points and wait for its new viewport.
    Resize(WindowResizeArgs),
    /// Expand, collapse to icons, or hide the shell navigation rails.
    Rails(WindowRailsArgs),
    /// Jump to a head line, base line or change in the current source diff.
    Jump(WindowJumpArgs),
    /// Show or hide the drafts panel in a review.
    Drafts(WindowDraftsArgs),
    List(WindowListArgs),
    Show(WindowShowArgs),
    Capture(WindowCaptureArgs),
    /// Attach a saved session to this window.
    Attach(WindowAttachArgs),
    /// Navigate the launcher's folder or JAR picker and choose a path.
    Choices(WindowChoicesArgs),
    /// Navigate the launcher's revision picker, browse history or choose a commit.
    Revisions(WindowRevisionsArgs),
    /// Show the Sessions launcher in this window.
    Launcher(WindowLauncherArgs),
    SelectFile(WindowSelectFileArgs),
    Explorer(WindowExplorerArgs),
    /// Filter changed files by path or change kind without modifying a saved view.
    Filter(WindowFilterArgs),
    RenderMode(WindowRenderModeArgs),
}
impl WindowArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            WindowCommand::CompareMethods(args) => args.invoke().await,
            WindowCommand::Methods(args) => args.invoke().await,
            WindowCommand::Class(args) => args.invoke().await,
            WindowCommand::Variants(args) => args.invoke().await,
            WindowCommand::Layout(args) => args.invoke().await,
            WindowCommand::Export(args) => args.invoke().await,
            WindowCommand::Browse(args) => args.invoke().await,
            WindowCommand::Preview(args) => args.invoke().await,
            WindowCommand::Links(args) => args.invoke().await,
            WindowCommand::Diff(args) => args.invoke().await,
            WindowCommand::Compare(args) => args.invoke().await,
            WindowCommand::Reload(args) => args.invoke().await,
            WindowCommand::Commands(args) => args.invoke().await,
            WindowCommand::Search(args) => args.invoke().await,
            WindowCommand::Find(args) => args.invoke().await,
            WindowCommand::Checks(args) => args.invoke().await,
            WindowCommand::Navigate(args) => args.invoke().await,
            WindowCommand::Definition(args) => args.invoke().await,
            WindowCommand::Step(args) => args.invoke().await,
            WindowCommand::Mark(args) => args.invoke().await,
            WindowCommand::Close(args) => args.invoke().await,
            WindowCommand::Editor(args) => args.invoke().await,
            WindowCommand::Comment(args) => args.invoke().await,
            WindowCommand::Submit(args) => args.invoke().await,
            WindowCommand::Tab(args) => args.invoke().await,
            WindowCommand::Resize(args) => args.invoke().await,
            WindowCommand::Rails(args) => args.invoke().await,
            WindowCommand::Jump(args) => args.invoke().await,
            WindowCommand::Drafts(args) => args.invoke().await,
            WindowCommand::List(args) => args.invoke().await,
            WindowCommand::Show(args) => args.invoke().await,
            WindowCommand::Capture(args) => args.invoke().await,
            WindowCommand::Attach(args) => args.invoke().await,
            WindowCommand::Launcher(args) => args.invoke().await,
            WindowCommand::Choices(args) => args.invoke().await,
            WindowCommand::Revisions(args) => args.invoke().await,
            WindowCommand::SelectFile(args) => args.invoke().await,
            WindowCommand::Explorer(args) => args.invoke().await,
            WindowCommand::Filter(args) => args.invoke().await,
            WindowCommand::RenderMode(args) => args.invoke().await,
        }
    }
}
