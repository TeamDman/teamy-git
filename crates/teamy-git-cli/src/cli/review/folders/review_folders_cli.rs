use crate::cli::output::CliOutput;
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
    /// Older folder, or the local repository root for --base-commit.
    #[facet(args::named)]
    pub base: String,
    /// Use this Git commit, tag or branch in --base instead of reading the working tree.
    #[facet(args::named)]
    pub base_commit: Option<String>,
    /// Subdirectory inside the Git commit, relative to its tree root.
    #[facet(args::named)]
    pub base_prefix: Option<String>,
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
        eyre::ensure!(
            self.pair.is_none() || (self.base_commit.is_none() && self.base_prefix.is_none()),
            "--pair requires two folders. For a Git base, choose the subdirectory with --base-prefix."
        );
        let store = SessionStore::new(AppHome::resolve()?);
        Ok(CliOutput::facet(ReviewFoldersOperation::execute_with_base(
            &store,
            ReviewFoldersRequest {
                base: self.base.into(),
                head: self.head.into(),
                session_id: self.session.map(SessionId::parse).transpose()?,
                view_id: self.view.map(ViewId::parse).transpose()?,
            }
            .select_pair(self.pair.as_deref())?,
            self.base_commit.as_deref(),
            self.base_prefix.as_deref(),
            cancel,
        )?))
    }
}
