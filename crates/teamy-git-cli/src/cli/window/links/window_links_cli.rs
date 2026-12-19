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
#[expect(
    clippy::struct_excessive_bools,
    reason = "The CLI flags are validated together and converted into one LinkAction."
)]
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
    /// Open plain source at the beginning of this numbered Markdown link.
    #[facet(args::named)]
    pub source: Option<usize>,
    /// Return to the original result list from a citation or address.
    #[facet(args::named, default)]
    pub resume: bool,
    /// Follow this numbered link from files links.
    #[facet(args::named)]
    pub link: Option<usize>,
    /// Local repository for cited GitHub commits. Requires --link or --check.
    #[facet(args::named)]
    pub repo: Option<String>,
    /// Expected view revision, required for --heading, --source and --link.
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
        let actions = [
            self.resume,
            self.dismiss,
            self.heading.is_some(),
            self.link.is_some(),
            self.source.is_some(),
            browsing,
        ];
        eyre::ensure!(
            actions.into_iter().filter(|v| *v).count() <= 1,
            "choose a list, --resume, --dismiss, --heading, --link or --source"
        );
        let numbered = self.link.or(self.heading).or(self.source);
        eyre::ensure!(
            numbered.is_some() == self.if_revision.is_some(),
            "--if-revision is required only for --link, --heading and --source"
        );
        let action = if let Some((number, revision)) = numbered.zip(self.if_revision) {
            eyre::ensure!(number > 0, "link and heading numbers start at 1");
            let expected_view_revision = Revision::new(revision)?;
            if self.heading.is_some() {
                LinkAction::Heading {
                    number,
                    expected_view_revision,
                }
            } else if self.source.is_some() {
                LinkAction::Source {
                    number,
                    expected_view_revision,
                }
            } else {
                LinkAction::Follow {
                    number,
                    expected_view_revision,
                    repo,
                }
            }
        } else if self.dismiss {
            LinkAction::Dismiss
        } else if self.resume {
            LinkAction::Resume
        } else if checking {
            eyre::ensure!(!self.headings, "choose --headings or --check");
            LinkAction::Check {
                query: self.query.unwrap_or_default(),
                filter: self.status.unwrap_or_default(),
                repo,
            }
        } else {
            LinkAction::Show {
                headings: self.headings,
                query: self.query.unwrap_or_default(),
            }
        };
        Ok(CliOutput::facet(client.links(&id, action).await?))
    }
}
