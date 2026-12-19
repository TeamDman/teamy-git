use crate::cli::output::CliOutput;
use crate::domain::DiffSide;
use crate::domain::FindOptions;
use crate::domain::Revision;
use crate::domain::SearchOptions;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::SearchAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Search filtered files and open a source occurrence in this window.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Search options and the dismiss switch are validated into one action"
)]
pub struct WindowSearchArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Text to find. Treated literally in each source row.
    #[facet(args::named)]
    pub text: Option<String>,
    /// Match the letter case of the text.
    #[facet(args::named, default)]
    pub case_sensitive: bool,
    /// Skip matches inside longer identifiers.
    #[facet(args::named, default)]
    pub whole_word: bool,
    /// Search added and removed lines only.
    #[facet(args::named, default)]
    pub changes_only: bool,
    /// Only consider rows present on base or head.
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// Number of matching occurrences to skip.
    #[facet(args::named)]
    pub offset: Option<usize>,
    /// Request the next or previous page of the open search.
    #[facet(args::named)]
    pub page: Option<String>,
    /// Open a visible result number in source view.
    #[facet(args::named)]
    pub pick: Option<usize>,
    /// View revision from window show. Required with --pick.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Close the search results.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowSearchArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let options = self.case_sensitive
            || self.whole_word
            || self.changes_only
            || self.side.is_some()
            || self.offset.is_some();
        eyre::ensure!(
            !options || self.text.is_some(),
            "Start a search with --text before supplying search options."
        );
        let action = match (
            self.text,
            self.page.as_deref(),
            self.pick,
            self.if_revision,
            self.dismiss,
        ) {
            (None, None, None, None, false) => SearchAction::Prompt,
            (Some(text), None, None, None, false) => SearchAction::Run {
                options: SearchOptions {
                    find: FindOptions {
                        text,
                        case_sensitive: self.case_sensitive,
                        whole_word: self.whole_word,
                    },
                    side: self.side,
                    changes_only: self.changes_only,
                },
                offset: self.offset.unwrap_or(0),
            },
            (None, Some("next"), None, None, false) => SearchAction::Page { forward: true },
            (None, Some("previous"), None, None, false) => SearchAction::Page { forward: false },
            (None, None, Some(number), Some(rev), false) if number > 0 => SearchAction::Pick {
                number,
                expected_view_revision: Revision::new(rev)?,
            },
            (None, None, None, None, true) => SearchAction::Dismiss,
            _ => {
                eyre::bail!(
                    "Use --text, --page next or previous, --pick NUMBER --if-revision VIEW, or --dismiss."
                );
            }
        };
        Ok(CliOutput::facet(client.search(&id, action).await?))
    }
}
