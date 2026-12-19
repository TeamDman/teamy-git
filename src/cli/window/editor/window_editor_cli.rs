use crate::cli::output::CliOutput;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::EditorAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Save, discard or reload the exact edit shown in a live review.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowEditorArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// One of save, discard or reload. Reload discards local changes.
    #[facet(args::named)]
    pub action: String,
    /// Live editor revision from window show. Changes with each edit.
    #[facet(args::named)]
    pub if_edit: u64,
}

impl WindowEditorArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let edit = self.if_edit;
        let action = match self.action.as_str() {
            "save" => EditorAction::Save { edit },
            "discard" => EditorAction::Discard { edit },
            "reload" => EditorAction::Reload { edit },
            _ => {
                eyre::bail!("--action must be save, discard or reload");
            }
        };
        Ok(CliOutput::facet(client.editor(&id, action).await?))
    }
}
