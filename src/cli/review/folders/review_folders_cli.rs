use crate::cli::output::CliOutput;
use crate::domain::FolderPair;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ReviewFoldersOperation;
use crate::operations::ReviewFoldersRequest;
use crate::operations::ReviewPairsOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;

/// Snapshot changed files from two local directories, including ignored files. Excludes .git metadata.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewFoldersArgs {
    /// Older folder to compare.
    #[facet(args::named)]
    pub base: String,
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
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let FolderPair { base, head } = if let Some(pair) = self.pair {
            ReviewPairsOperation::execute(Path::new(&self.base), Path::new(&self.head))?
                .resolve(&pair)?
        } else {
            FolderPair {
                base: self.base,
                head: self.head,
            }
        };
        let store = SessionStore::new(AppHome::resolve()?);
        Ok(CliOutput::facet(ReviewFoldersOperation::execute(
            &store,
            ReviewFoldersRequest {
                base: base.into(),
                head: head.into(),
                session_id: self.session.map(SessionId::parse).transpose()?,
                view_id: self.view.map(ViewId::parse).transpose()?,
            },
        )?))
    }
}
