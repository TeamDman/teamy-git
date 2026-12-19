use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::ExportAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Preview or copy saved review drafts as Markdown in this window.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "The CLI switches are validated together and converted to a single ExportAction."
)]
pub struct WindowExportArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Include selected excerpts with the comments.
    #[facet(args::named, default)]
    pub include_quotes: bool,
    /// Include outdated comments in a separate section.
    #[facet(args::named, default)]
    pub include_stale: bool,
    /// Expected session revision, required for --copy.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Copy the open preview with exactly these options to the clipboard.
    #[facet(args::named, default)]
    pub copy: bool,
    /// Close the export preview.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowExportArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let expected = self.if_revision.map(Revision::new).transpose()?;
        let action = if self.dismiss {
            eyre::ensure!(
                !self.copy && expected.is_none() && !self.include_quotes && !self.include_stale,
                "--dismiss cannot be combined with export options"
            );
            ExportAction::Dismiss
        } else if self.copy {
            ExportAction::Copy {
                expected_session_revision: expected
                    .ok_or_else(|| eyre::eyre!("--copy requires --if-revision"))?,
                include_quotes: self.include_quotes,
                include_stale: self.include_stale,
            }
        } else {
            ExportAction::Show {
                expected_session_revision: expected,
                include_quotes: self.include_quotes,
                include_stale: self.include_stale,
            }
        };
        Ok(CliOutput::facet(client.export(&id, action).await?))
    }
}
