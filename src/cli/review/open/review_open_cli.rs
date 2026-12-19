use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ReviewOpenOperation;
use crate::operations::ReviewOpenRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;

/// Create a saved session and view without opening a window.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewOpenArgs {
    /// Repository path.
    #[facet(args::named)]
    pub repo: String,
    /// Base revision, e.g. main, HEAD^, a tag or a commit ID.
    #[facet(args::named)]
    pub base: String,
    /// Head revision, e.g. HEAD, a branch or a commit ID.
    #[facet(args::named)]
    pub head: String,
    /// Optional explicit merge base revision.
    #[facet(args::named)]
    pub merge_base: Option<String>,
    /// Optional remote URL for provenance.
    #[facet(args::named)]
    pub remote_url: Option<String>,
    /// Pull request number.
    #[facet(args::named)]
    pub pr: Option<u64>,
    /// Session ID to create (generated if omitted).
    #[facet(args::named)]
    pub session: Option<String>,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
}

impl ReviewOpenArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = ReviewOpenOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<ReviewOpenRequest> {
        Ok(ReviewOpenRequest {
            remote_url: self.remote_url,
            pr_number: self.pr,
            session_id: self.session.map(SessionId::parse).transpose()?,
            view_id: self.view.map(ViewId::parse).transpose()?,
            ..ReviewOpenRequest::from_revisions(
                Path::new(&self.repo),
                &self.base,
                &self.head,
                self.merge_base.as_deref(),
            )?
        })
    }
}
