pub mod gametest;
pub mod hotkeys;
pub mod hub;
pub mod recent_folders;
pub mod workspace;
pub mod zoom;
use crate::CliHost;
use crate::cli::gametest::GametestArgs;
use crate::cli::hotkeys::HotkeysArgs;
use crate::cli::hub::HubArgs;
use crate::cli::recent_folders::RecentFoldersArgs;
use crate::cli::workspace::WorkspaceArgs;
use crate::cli::zoom::ZoomArgs;
pub mod locate;
use crate::cli::locate::LocateArgs;
pub mod source;
use crate::cli::source::SourceArgs;
pub mod cache;
pub mod command_shapes;
pub mod draft;
mod draft_body_input;
pub mod facet_shape;
pub mod files;
pub mod global_args;
pub mod gui;
pub mod home;
pub mod init;
pub mod output;
pub mod repo;
pub mod repos;
pub mod review;
pub mod serve;
pub mod session;
pub mod view;
pub mod window;
use crate::cli::cache::CacheArgs;
use crate::cli::draft::DraftArgs;
use crate::cli::files::FilesArgs;
use crate::cli::global_args::GlobalArgs;
use crate::cli::gui::GuiArgs;
use crate::cli::home::HomeArgs;
use crate::cli::init::InitArgs;
use crate::cli::output::CliOutput;
use crate::cli::repo::RepoArgs;
use crate::cli::repos::ReposArgs;
use crate::cli::review::ReviewArgs;
use crate::cli::serve::ServeArgs;
use crate::cli::session::SessionArgs;
use crate::cli::view::ViewArgs;
use crate::cli::window::WindowArgs;
use arbitrary::Arbitrary;
use arbitrary::Unstructured;
use eyre::Context;
use facet::Facet;
use figue::FigueBuiltins;
use figue::{self as args};
use std::env;
use std::ffi::OsStr;
use teamy_cancellation::CancellationScope;
use tokio::runtime::Builder;

/// Read-only source review with local draft annotations.
///
/// Environment variables:
/// - `TEAMY_GIT_HOME` overrides the application home for saved sessions and views.
/// - `TEAMY_GIT_CACHE` overrides the disposable cache directory.
/// - `RUST_LOG` provides a tracing filter when `--log-filter` is omitted.
#[derive(Facet, Arbitrary, Debug, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct Cli {
    /// Global arguments (`debug`, `log_filter`, `log_file`).
    #[facet(flatten)]
    pub global_args: GlobalArgs,

    /// Standard CLI options (help, version, completions).
    #[facet(flatten)]
    #[arbitrary(default)]
    pub builtins: FigueBuiltins,

    /// The command to run; omitted opens the review window.
    #[facet(args::subcommand)]
    #[arbitrary(with = arbitrary_command)]
    pub command: Option<Command>,
}

// The round-trip test needs the same number of cases for *each leaf*.
// A derived Option<Command> spends half its samples on an empty invocation,
// then reaches a specific window explorer action only about once in 4,000.
// Give the large trees more turns, keeping the derived generator for
// every command (including new variants) and every argument inside it.
fn arbitrary_command(input: &mut Unstructured<'_>) -> arbitrary::Result<Option<Command>> {
    Ok(match input.int_in_range(0..=15_u8)? {
        0 => None,
        1..=6 => Some(Command::Window(input.arbitrary()?)),
        7..=8 => Some(Command::View(input.arbitrary()?)),
        9 => Some(Command::Files(input.arbitrary()?)),
        _ => Some(input.arbitrary()?),
    })
}

impl Cli {
    /// Build the production [`figue::Config`] for parsing `args`, including
    /// help metadata, per-command `--shape`, and top-level `shape` support.
    ///
    /// # Panics
    /// Panics if the command schema is invalid.
    #[must_use]
    pub fn config_from_args<I, S>(
        args: I,
        version: String,
        revision: &'static str,
    ) -> figue::Config<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        figue::builder::<Self>()
            .expect("schema should be valid")
            .cli(move |cli| cli.args_os(args).strict())
            .help(move |help| {
                help.version(version)
                    .include_implementation_source_file(true)
                    .include_implementation_github_url("TeamDman/teamy-git", revision)
            })
            .shape(command_shapes::configure_shapes)
            .build()
    }

    /// Parse the process arguments, including help, version, completions, and shapes.
    ///
    /// # Panics
    /// Panics if the command schema is invalid. Figue handles user errors.
    #[must_use]
    pub fn parse(version: String, revision: &'static str) -> Self {
        figue::Driver::new(Self::config_from_args(
            env::args_os().skip(1),
            version,
            revision,
        ))
        .run()
        .unwrap()
    }

    /// # Errors
    ///
    /// This function will return an error if the tokio runtime cannot be built or if the command fails.
    pub fn invoke(
        self,
        cancellation: &CancellationScope,
        host: &CliHost,
    ) -> eyre::Result<CliOutput> {
        let runtime = Builder::new_multi_thread()
            .enable_all()
            .build()
            .wrap_err("Failed to build tokio runtime")?;
        runtime.block_on(cancellation.cancellable_scope(|cancellation| async move {
            match self.command {
                Some(command) => command.invoke(&cancellation, host).await,
                None => GuiArgs::default().invoke(host),
            }
        }))
    }
}

/// Read-only source review with local draft annotations.
#[derive(Facet, Arbitrary, Debug, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum Command {
    /// Discover, plan, and run SFM `GameTests`.
    Gametest(GametestArgs),
    /// Inspect and change the review content font size.
    Zoom(ZoomArgs),
    /// Inspect, customize or restore keyboard shortcuts.
    Hotkeys(HotkeysArgs),
    /// Query and refresh local catalogs of public GitHub data.
    Hub(HubArgs),
    /// Add, remove or list folder references for reviews.
    Workspace(WorkspaceArgs),
    /// List, add or forget recent folder comparison inputs.
    RecentFolders(RecentFoldersArgs),
    /// Find local Git and Cargo projects in the Teamy MFT index or explicit roots.
    Locate(LocateArgs),
    /// Inspect source locations.
    Source(SourceArgs),
    /// Open the review window.
    Gui(GuiArgs),
    /// Cache-related commands.
    Cache(CacheArgs),
    /// Start a pinned review or attach to a saved view.
    Review(ReviewArgs),
    /// Browse directories and inspect repositories without changing them.
    Repo(RepoArgs),
    /// Inspect recent activity across local Git repositories.
    Repos(ReposArgs),
    /// Inspect saved sessions and update comparisons.
    Session(SessionArgs),
    /// Inspect changed files in a pinned comparison.
    Files(FilesArgs),
    /// Manage independent saved views.
    View(ViewArgs),
    /// Inspect and control running review windows.
    Window(WindowArgs),
    /// Manage private local review drafts.
    Draft(DraftArgs),
    /// Home-related commands.
    Home(HomeArgs),
    /// Scaffold a new Teamy Rust CLI repository.
    Init(InitArgs),
    /// Serve one pinned folder review to the Android client over a private proxy.
    Serve(ServeArgs),
}

impl Command {
    /// # Errors
    ///
    /// This function will return an error if the subcommand fails.
    pub async fn invoke(
        self,
        cancellation: &CancellationScope,
        host: &CliHost,
    ) -> eyre::Result<CliOutput> {
        match self {
            Command::Hotkeys(args) => args.invoke(),
            Command::Hub(args) => args.invoke(cancellation, host.stars_terminal).await,
            Command::Zoom(args) => args.invoke(),
            Command::Gametest(args) => args.invoke(cancellation),
            Command::Workspace(args) => args.invoke(),
            Command::RecentFolders(args) => args.invoke(),
            Command::Locate(args) => args.invoke(cancellation, host),
            Command::Source(args) => args.invoke(host),
            Command::Gui(args) => args.invoke(host),
            Command::Cache(args) => args.invoke(),
            Command::Review(args) => args.invoke(cancellation, host).await,
            Command::Repo(args) => args.invoke(cancellation).await,
            Command::Repos(args) => args.invoke(cancellation),
            Command::Session(args) => args.invoke(),
            Command::Files(args) => args.invoke(cancellation).await,
            Command::View(args) => args.invoke(),
            Command::Window(args) => args.invoke().await,
            Command::Draft(args) => args.invoke(),
            Command::Home(args) => args.invoke(),
            Command::Init(args) => args.invoke(host.source_dir),
            Command::Serve(args) => args.invoke(cancellation).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::review::ReviewCommand;
    use crate::cli::review::gui::ReviewGuiArgs;

    #[test]
    fn sessionless_gui_commands() {
        let cli = figue::from_slice::<Cli>(&[]).unwrap();
        assert!(cli.command.is_none());
        let cli = figue::from_slice::<Cli>(&["gui"]).unwrap();
        assert_eq!(cli.command, Some(Command::Gui(GuiArgs::default())));
        let cli = figue::from_slice::<Cli>(&["review", "gui"]).unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Review(ReviewArgs {
                command: ReviewCommand::Gui(ReviewGuiArgs::default())
            }))
        );
    }
}
