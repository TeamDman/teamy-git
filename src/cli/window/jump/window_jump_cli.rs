use crate::cli::output::CliOutput;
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
    /// One-based change number, next or previous.
    #[facet(args::named)]
    pub change: Option<String>,
}

impl WindowJumpArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let target = match (self.line, self.base_line, self.change) {
            (Some(n), None, None) => SourceTarget::Head(n),
            (None, Some(n), None) => SourceTarget::Base(n),
            (None, None, Some(change)) => SourceTarget::change(&change)?,
            _ => {
                eyre::bail!("specify exactly one of --line, --base-line or --change");
            }
        };
        Ok(CliOutput::facet(client.jump(&id, target).await?))
    }
}
