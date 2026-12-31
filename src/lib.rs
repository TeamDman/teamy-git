pub use teamy_git_cli::CliHost;
pub use teamy_git_cli::cli;
pub use teamy_git_desktop::gui;
pub use teamy_git_review::document;
pub use teamy_git_review::domain;
pub use teamy_git_review::git_review;
pub mod logging_init;
pub use teamy_git_cli::operations;
pub use teamy_git_review::paths;
pub use teamy_git_review::store;
#[cfg(feature = "inline-terminal")]
pub mod terminal;
#[cfg(feature = "ui-process")]
pub mod ui_process;
pub use teamy_git_window::window_ipc;
#[cfg(all(windows, feature = "windows-foundation"))]
pub mod windows_foundation;
#[cfg(windows)]
pub mod windows_startup;

use crate::cli::Cli;
use crate::cli::Command;
use chrono::DateTime;
use chrono::Local;
use chrono::Utc;
use std::fmt;
use std::io::BufWriter;
use std::io::IsTerminal;
#[cfg(feature = "inline-terminal")]
use std::io::Write;
use std::io::{self};
use std::path::Path;
use teamy_cancellation::CtrlCHandler;
#[cfg(feature = "inline-terminal")]
use tracing_subscriber::fmt::writer::BoxMakeWriter;

/// Version string combining package version, git repository metadata, and build time.
fn version() -> String {
    let built_at = option_env!("BUILD_TIMESTAMP_UNIX")
        .and_then(|value| value.parse::<i64>().ok())
        .and_then(|timestamp| DateTime::<Utc>::from_timestamp(timestamp, 0))
        .map_or_else(
            || "unknown build time".to_string(),
            |timestamp| {
                timestamp
                    .with_timezone(&Local)
                    .format("%Y-%m-%d %H:%M:%S %Z")
                    .to_string()
            },
        );

    format!(
        "{} (repo {}, branch {}, rev {}, worktree {}, built {})",
        env!("CARGO_PKG_VERSION"),
        env!("GIT_REPOSITORY_URL"),
        env!("GIT_BRANCH"),
        env!("GIT_REVISION"),
        env!("GIT_WORKTREE_STATUS"),
        built_at,
    )
}

/// Expected operational errors from the hub have a concise console form.
/// The source chain remains available in debug mode.
#[derive(Debug)]
pub struct HubFailure(String);

impl fmt::Display for HubFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Entrypoint for the program.
///
/// # Errors
///
/// This function will return an error if `color_eyre` installation, CLI parsing, logging initialization, command execution, or command output rendering fails.
///
/// # Panics
///
/// Panics if the CLI schema is invalid (should never happen with correct code).
pub fn main() -> eyre::Result<()> {
    // Install color_eyre for better error reports
    color_eyre::install()?;
    let cancellation_token = CtrlCHandler::default().install()?;

    #[cfg(windows)]
    {
        // Enable ANSI support on Windows
        // This fails in a pipe scenario, so we ignore the error
        let _ = windows_startup::enable_ansi_support();

        // Warn if UTF-8 is not enabled on Windows
        #[cfg(windows)]
        windows_startup::warn_if_utf8_not_enabled();
    };

    let cli = Cli::parse(version(), env!("GIT_REVISION"));
    let brief = matches!(&cli.command, Some(Command::Hub(_))) && !cli.global_args.debug;
    #[cfg(feature = "inline-terminal")]
    let logs = terminal::stars::enabled(&cli).then(terminal::TerminalLogBuffer::default);
    let host = CliHost {
        version: env!("CARGO_PKG_VERSION"),
        revision: env!("GIT_REVISION"),
        built_at: env!("BUILD_TIMESTAMP_UNIX"),
        source_dir: Path::new(env!("CARGO_MANIFEST_DIR")),
        open_window: gui::ReviewGuiLauncher::run_with_display,
        #[cfg(feature = "inline-terminal")]
        stars_terminal: logs.is_some().then_some(terminal::stars::present),
        #[cfg(not(feature = "inline-terminal"))]
        stars_terminal: None,
    };

    let _stop_after_duration_thread = cli
        .global_args
        .stop_after
        .start_stop_after_duration_thread(cancellation_token.clone())?;

    // The human tracing sink must not write through the inline viewport.
    // File tracing and cancellation keep their normal paths.
    #[cfg(feature = "inline-terminal")]
    let writer = logs.clone().map(BoxMakeWriter::new);
    #[cfg(not(feature = "inline-terminal"))]
    let writer = None;
    logging_init::init_logging_to(&cli.global_args, cancellation_token.clone(), writer)?;

    // Invoke whatever command was requested and render its output once at the top level
    let requested_output_format = cli.global_args.output_format;
    let result: eyre::Result<()> = cancellation_token.with_scope(|cancellation| {
        let output = cli.invoke(&cancellation, &host)?;
        cancellation.bail_if_cancelled()?;
        let stdout = io::stdout();
        let output_is_terminal = stdout.is_terminal();
        // Redirected stdout is still line-buffered. Combine the many small
        // writes and newlines in a report before handing them to the pipe.
        let mut writer = BufWriter::with_capacity(64 * 1024, stdout.lock());
        let result = tracing::info_span!("emit_command_output").in_scope(|| {
            output.emit_to(
                &mut writer,
                requested_output_format,
                output_is_terminal,
                &cancellation,
            )
        });
        // emit_to flushes on success. Never retry a failed or cancelled
        // partial write from BufWriter's destructor.
        let _ = writer.into_parts();
        result?;
        cancellation.bail_if_cancelled()?;
        Ok(())
    });
    #[cfg(feature = "inline-terminal")]
    if let Some(logs) = logs {
        let mut sink = io::stderr().lock();
        let snapshot = logs.snapshot(usize::MAX)?;
        if snapshot.evicted > 0 {
            writeln!(sink, "{} older log messages omitted", snapshot.evicted)?;
        }
        for entry in snapshot.entries {
            writeln!(
                sink,
                "{}",
                terminal::escape_terminal_text(entry.text.trim_end())
            )?;
        }
    }
    if brief {
        return result.map_err(|error| {
            let concise = HubFailure(error.to_string());
            error.wrap_err(concise)
        });
    }
    result
}
