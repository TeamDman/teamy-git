use crate::cli::output::CliOutput;
use crate::domain::DiffSide;
use crate::domain::Revision;
use crate::domain::SourceTarget;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Jump to a head line, base line or change in the current source diff.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowJumpArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// One-based head line number.
    #[facet(args::named)]
    pub line: Option<usize>,
    /// One-based base line number, including removed text.
    #[facet(args::named)]
    pub base_line: Option<usize>,
    /// One-based Unicode scalar position within the requested line.
    #[facet(args::named)]
    pub column: Option<usize>,
    /// One-based change number, next or previous.
    #[facet(args::named)]
    pub change: Option<String>,
    /// Expected view revision. Supply this to open source beside a Markdown preview.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
}

impl WindowJumpArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let target = match (self.line, self.base_line, self.change) {
            (Some(n), None, None) => SourceTarget::line(DiffSide::Head, n, self.column),
            (None, Some(n), None) => SourceTarget::line(DiffSide::Base, n, self.column),
            (None, None, Some(_)) if self.column.is_some() => {
                eyre::bail!("--column requires --line or --base-line");
            }
            (None, None, Some(change)) => SourceTarget::change(&change)?,
            _ => {
                eyre::bail!("specify exactly one of --line, --base-line or --change");
            }
        };
        let state = if let Some(revision) = self.if_revision {
            client
                .reveal_source(&id, target, Revision::new(revision)?)
                .await?
        } else {
            client.jump(&id, target).await?
        };
        Ok(CliOutput::facet(state))
    }
}
