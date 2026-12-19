use crate::cli::output::CliOutput;
use crate::cli::review::TagMatchingArgs;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ReviewFoldersOperation;
use crate::operations::ReviewFoldersRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

/// Snapshot a folder against a local folder or Git revision. Excludes .git metadata.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewFoldersArgs {
    /// Older folder, or the local repository root for --base-commit or --tag-prefix.
    #[facet(args::named)]
    pub base: String,
    /// Use this Git commit, tag or branch in --base instead of reading the working tree.
    #[facet(args::named)]
    pub base_commit: Option<String>,
    #[facet(flatten, default)]
    pub tags: TagMatchingArgs,
    /// Newer folder to review.
    #[facet(args::named)]
    pub head: String,
    /// Exact child name or source path from review pairs, such as mc-1.21.1/src.
    #[facet(args::named)]
    pub pair: Option<String>,
    /// Session ID to create (generated if omitted).
    #[facet(args::named)]
    pub session: Option<String>,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
}

impl ReviewFoldersArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let request = ReviewFoldersRequest {
            base: self.base.into(),
            head: self.head.into(),
            session_id: self.session.map(SessionId::parse).transpose()?,
            view_id: self.view.map(ViewId::parse).transpose()?,
        };
        if self.tags.tag_prefix.is_some() || self.tags.folder_prefix.is_some() {
            eyre::ensure!(
                self.base_commit.is_none(),
                "Choose --tag-prefix or --base-commit."
            );
            let tags = self
                .tags
                .parse()?
                .ok_or_else(|| eyre::eyre!("Choose a tag prefix."))?;
            let key = self.pair.as_deref().ok_or_else(|| {
                eyre::eyre!("Choose one --pair from review pairs when using --tag-prefix.")
            })?;
            return Ok(CliOutput::facet(ReviewFoldersOperation::execute_tagged(
                &store, request, &tags, key, cancel,
            )?));
        }
        eyre::ensure!(
            self.pair.is_none() || (self.base_commit.is_none() && self.tags.base_prefix.is_none()),
            "Use --pair with two folders or --tag-prefix. To select a single Git revision, choose its subdirectory with --base-prefix."
        );
        Ok(CliOutput::facet(ReviewFoldersOperation::execute_with_base(
            &store,
            request.select_pair(self.pair.as_deref())?,
            self.base_commit.as_deref(),
            self.tags.base_prefix.as_deref(),
            cancel,
        )?))
    }
}
