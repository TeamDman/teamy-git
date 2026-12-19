use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Show hidden context around one head line in the live reader.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowDiffExpandArgs {
    /// Window ID.
    #[facet(args::named)]
    pub window: String,
    /// One-based head line within a hidden run of unchanged lines.
    #[facet(args::named)]
    pub line: usize,
}

impl WindowDiffExpandArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(client.expand_diff(&id, self.line).await?))
    }
}
