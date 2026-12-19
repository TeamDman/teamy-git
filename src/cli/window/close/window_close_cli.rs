use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::CloseAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Close this window or respond to its unsaved draft prompt.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowCloseArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// When a prompt is visible, save, discard or cancel.
    #[facet(args::named)]
    pub decision: Option<String>,
    /// Live editor revision required for a decision.
    #[facet(args::named)]
    pub if_edit: Option<u64>,
}

impl WindowCloseArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let action = match (self.decision.as_deref(), self.if_edit) {
            (None, None) => CloseAction::Request,
            (Some("cancel"), Some(edit)) => CloseAction::Cancel { edit },
            (Some("discard"), Some(edit)) => CloseAction::Discard { edit },
            (Some("save"), Some(edit)) => CloseAction::Save { edit },
            _ => {
                eyre::bail!("use --decision save, discard or cancel together with --if-edit");
            }
        };
        Ok(CliOutput::facet(client.close(&id, action).await?))
    }
}
