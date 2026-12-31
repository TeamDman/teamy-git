//! Inline stars browser. The executable owns raw mode, the cursor and the
//! tracing sink. The GitHub library owns data, retries and publication.
mod picker;
mod render;
mod session;
mod state;
#[cfg(test)]
mod tests;

use super::InlineTerminal;
use super::escape_terminal_text;
use crate::cli::Cli;
use crate::cli::Command;
use crate::cli::hub::HubCommand;
use crate::cli::hub::stars::StarAction;
use crate::cli::output::CliOutput;
use eyre::ensure;
use eyre::eyre;
use session::Session;
use state::Screen;
use std::env;
use std::io;
use std::io::IsTerminal;
use std::pin::Pin;
use teamy_cancellation::CancellationScope;
use teamy_git_github::stars::RefreshMode;
use teamy_git_github::stars::StarStore;

pub(crate) fn enabled(cli: &Cli) -> bool {
    matches!(&cli.command, Some(Command::Hub(hub)) if matches!(hub.command,HubCommand::Stars(_)))
        && cli.global_args.output_format.is_none()
        && io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && env::var_os("TERM").is_none_or(|value| value != "dumb")
}

fn clean(text: &str) -> String {
    escape_terminal_text(text).replace(['\n', '\t'], " ")
}

pub(crate) fn present(
    store: StarStore,
    action: StarAction,
    cancel: &CancellationScope,
) -> Pin<Box<dyn Future<Output = eyre::Result<CliOutput>> + '_>> {
    Box::pin(run(store, action, cancel))
}

async fn run(
    store: StarStore,
    action: StarAction,
    cancel: &CancellationScope,
) -> eyre::Result<CliOutput> {
    let (query, mode, max_pages, offline) = match action {
        StarAction::List { query, offline } => (query, RefreshMode::Update, None, offline),
        StarAction::Refresh {
            query,
            max_pages,
            resume,
        } => (
            query,
            if resume {
                RefreshMode::Resume
            } else {
                RefreshMode::Refresh
            },
            max_pages,
            false,
        ),
    };
    let browse = mode == RefreshMode::Update;
    let query = store.bind(&query)?;
    let user = query
        .user()
        .ok_or_else(|| eyre!("Missing GitHub login"))?
        .to_string();
    let mut screen = Screen::new(user, browse, offline, query.since());
    if browse {
        if let Some(list) = store.snapshot(&query)? {
            screen.load(list);
        } else {
            ensure!(
                !offline,
                "No saved stars for {}. Omit --offline to fetch them",
                screen.user
            );
        }
    }
    let mut ui = InlineTerminal::open(io::stdout(), if browse { 15 } else { 3 })?;
    let result = Session {
        ui: &mut ui,
        screen,
        store,
        query,
        mode,
        max_pages,
    }
    .run(cancel)
    .await;
    match (result, ui.close()) {
        (Err(error), Err(restore)) => {
            let summary = format!("{error}. Terminal restoration also failed ({restore})");
            Err(error.wrap_err(summary))
        }
        (result, Ok(())) => result,
        (Ok(_), Err(restore)) => Err(restore.into()),
    }
}
