use crate::cli::output::CliOutput;
use crate::domain::ExplorerAnchor;
use crate::domain::ExplorerFocus;
use crate::domain::ExplorerRowAction;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Move the live Explorer cursor, open its file or toggle its folder.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowExplorerFocusArgs {
    /// Live window ID.
    #[facet(args::named)]
    pub window: String,
    /// Navigation action. Defaults to the current file or first available row.
    #[facet(args::named)]
    pub action: Option<ExplorerRowAction>,
    /// Focus a changed file by its full path in the current rows.
    #[facet(args::named)]
    pub to: Option<String>,
    /// Focus a visible folder by its full path.
    #[facet(args::named)]
    pub folder: Option<String>,
    /// Expected live view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowExplorerFocusArgs {
    /// # Errors
    /// Rejects conflicting options, stale views and unavailable rows.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let focus = match (self.action, self.to, self.folder) {
            (action, None, None) => ExplorerFocus::Action(action.unwrap_or_default()),
            (None, Some(path), None) => ExplorerFocus::Row(ExplorerAnchor {
                path: RepoRelativePath::parse(path)?,
                folder: false,
            }),
            (None, None, Some(path)) => ExplorerFocus::Row(ExplorerAnchor {
                path: RepoRelativePath::parse(path)?,
                folder: true,
            }),
            _ => {
                eyre::bail!("Choose one of --action, --to or --folder.");
            }
        };
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(
            client
                .focus_explorer(&id, focus, Revision::new(self.if_revision)?)
                .await?,
        ))
    }
}
