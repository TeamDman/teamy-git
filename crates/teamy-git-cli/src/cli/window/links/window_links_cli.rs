use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::operations::LinkFilter;
use crate::paths::AppHome;
use crate::window_ipc::LinkAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path;

/// Browse or follow links and headings in rendered Markdown.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowLinksArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Filter the list by words in the label or destination.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Check pinned paths, headings and cited line ranges locally.
    #[facet(args::named, default)]
    pub check: bool,
    /// Filter local verification results. Implies --check.
    #[facet(args::named)]
    pub status: Option<LinkFilter>,
    /// List headings instead of links.
    #[facet(args::named, default)]
    pub headings: bool,
    /// Jump to this numbered heading from files links.
    #[facet(args::named)]
    pub heading: Option<usize>,
    /// Follow this numbered link from files links.
    #[facet(args::named)]
    pub link: Option<usize>,
    /// Local repository for cited GitHub commits. Requires --link or --check.
    #[facet(args::named)]
    pub repo: Option<String>,
    /// Expected view revision, required for --heading and --link.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Return to the reader.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowLinksArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let checking = self.check || self.status.is_some();
        let browsing = self.query.is_some() || self.headings || checking;
        eyre::ensure!(
            self.repo.is_none() || self.link.is_some() || checking,
            "--repo requires --link or --check"
        );
        let repo = if let Some(value) = self.repo {
            eyre::ensure!(!value.trim().is_empty(), "expected a local repository path");
            Some(
                path::absolute(value)?
                    .into_os_string()
                    .into_string()
                    .map_err(|_path| eyre::eyre!("repository path is not UTF-8"))?,
            )
        } else {
            None
        };
        let action = match (self.link, self.heading, self.if_revision, self.dismiss) {
            (None, None, None, false) if checking => {
                eyre::ensure!(!self.headings, "choose --headings or --check");
                LinkAction::Check {
                    query: self.query.unwrap_or_default(),
                    filter: self.status.unwrap_or_default(),
                    repo,
                }
            }
            (None, None, None, false) => LinkAction::Show {
                headings: self.headings,
                query: self.query.unwrap_or_default(),
            },
            (None, None, None, true) if !browsing => LinkAction::Dismiss,
            (Some(number), None, Some(rev), false) if !browsing && number > 0 => {
                LinkAction::Follow {
                    number,
                    expected_view_revision: Revision::new(rev)?,
                    repo,
                }
            }
            (None, Some(number), Some(rev), false) if !browsing && number > 0 => {
                LinkAction::Heading {
                    number,
                    expected_view_revision: Revision::new(rev)?,
                }
            }
            _ => {
                eyre::bail!(
                    "choose a list (--headings, --check or --query), --dismiss, or one positive --link or --heading with --if-revision"
                );
            }
        };
        Ok(CliOutput::facet(client.links(&id, action).await?))
    }
}
