use crate::cli::output::CliOutput;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::BrowseAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Browse the pinned tree or preview a result in this window.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "These switches select mutually exclusive browser commands"
)]
pub struct WindowBrowseArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// List the head (default) or the comparison's merge base.
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// Subdirectory relative to the review root.
    #[facet(args::named)]
    pub directory: Option<String>,
    /// Search paths under this directory for all words. Implies --recursive.
    #[facet(args::named)]
    pub query: Option<String>,
    /// List regular files in subdirectories too.
    #[facet(args::named, default)]
    pub recursive: bool,
    /// Skip this many matching entries.
    #[facet(args::named, default)]
    pub offset: usize,
    /// Jump to the next or previous page.
    #[facet(args::named)]
    pub page: Option<String>,
    /// Open a folder or preview a file by number in the current results.
    #[facet(args::named)]
    pub pick: Option<usize>,
    /// Current view revision, required with --pick.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Go up one directory.
    #[facet(args::named, default)]
    pub parent: bool,
    /// Restore the last browser after a preview, or start at the root.
    #[facet(args::named, default)]
    pub resume: bool,
    /// Close the file browser.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowBrowseArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let list = self.side.is_some()
            || self.directory.is_some()
            || self.query.is_some()
            || self.recursive
            || self.offset != 0;
        let options = [
            list,
            self.parent,
            self.resume,
            self.dismiss,
            self.page.is_some(),
            self.pick.is_some(),
        ];
        eyre::ensure!(
            options.iter().filter(|value| **value).count() <= 1,
            "choose a listing, --pick, --page, --parent, --resume or --dismiss"
        );
        eyre::ensure!(
            self.if_revision.is_none() || self.pick.is_some(),
            "--if-revision requires --pick"
        );
        let action = if let Some(number) = self.pick {
            eyre::ensure!(number > 0, "entry numbers start at one");
            BrowseAction::Pick {
                number,
                expected_view_revision: Revision::new(
                    self.if_revision
                        .ok_or_else(|| eyre::eyre!("--pick requires --if-revision"))?,
                )?,
            }
        } else if let Some(page) = self.page {
            BrowseAction::Page {
                forward: match page.as_str() {
                    "next" => true,
                    "previous" => false,
                    _ => {
                        eyre::bail!("--page must be next or previous");
                    }
                },
            }
        } else if self.parent {
            BrowseAction::Parent
        } else if self.resume {
            BrowseAction::Resume
        } else if self.dismiss {
            BrowseAction::Dismiss
        } else {
            BrowseAction::List {
                side: self.side.unwrap_or_default(),
                directory: self.directory.map(RepoRelativePath::parse).transpose()?,
                query: self.query.unwrap_or_default(),
                recursive: self.recursive,
                offset: self.offset,
            }
        };
        Ok(CliOutput::facet(client.browse(&id, action).await?))
    }
}
