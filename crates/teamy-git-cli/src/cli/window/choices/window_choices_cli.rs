use crate::cli::output::CliOutput;
use crate::domain::ChoiceAction;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::ChoiceRequest;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Navigate the folder, JAR or GitHub pull request picker in the launcher.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowChoicesArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Browse a directory before filtering. Relative paths start at the displayed folder.
    /// A Windows drive letter like D: opens its root.
    #[facet(args::named)]
    pub path: Option<String>,
    /// Match words in one result. Use an empty string to clear.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Focus a visible entry by exact name or pull request number before acting.
    #[facet(args::named)]
    pub to: Option<String>,
    /// Open enters a folder. Choose accepts a result. Use-current accepts the displayed folder.
    /// In the workspace folder picker, accepting a folder saves the root.
    /// For GitHub, open or choose opens the review in place. More loads another page.
    /// Native opens the Windows dialog from a path picker, then returns immediately.
    /// Use window show to check the result. Headless windows only support the in-app picker.
    #[facet(args::named)]
    pub action: Option<ChoiceAction>,
}

impl WindowChoicesArgs {
    /// # Errors
    /// Returns input, folder, workspace or IPC errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let request = ChoiceRequest {
            path: self.path,
            query: self.query,
            to: self.to,
            action: self.action.unwrap_or_default(),
        };
        Ok(CliOutput::facet(client.choices(&id, request).await?))
    }
}
