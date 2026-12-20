use crate::cli::output::CliOutput;
use crate::domain::RevisionKind;
use crate::domain::RevisionPickerAction;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::RevisionPickerRequest;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Control the open base or head revision picker in a launcher.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowRevisionsArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Filter the displayed choices by type.
    #[facet(args::named)]
    pub kind: Option<RevisionKind>,
    /// Match words in names, commit IDs, subjects or authors. Use an empty string to clear.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Focus an exact full reference name or a full commit ID in the matches before acting.
    #[facet(args::named)]
    pub to: Option<String>,
    /// History follows a reference. Older loads more commits. Choose fills one side.
    /// Single fills both sides from a commit and its first parent. Back returns without choosing.
    #[facet(args::named)]
    pub action: Option<RevisionPickerAction>,
}

impl WindowRevisionsArgs {
    /// # Errors
    /// Returns validation, history and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let request = RevisionPickerRequest {
            kind: self.kind,
            query: self.query,
            to: self.to,
            action: self.action.unwrap_or_default(),
        };
        Ok(CliOutput::facet(client.revisions(&id, request).await?))
    }
}
