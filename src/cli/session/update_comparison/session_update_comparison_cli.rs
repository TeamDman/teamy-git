use crate::cli::output::CliOutput;
use crate::domain::GitObjectId;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::SessionUpdateComparisonOperation;
use crate::operations::SessionUpdateComparisonRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Change the pinned comparison and retain existing drafts.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SessionUpdateComparisonArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Base commit object ID.
    #[facet(args::named)]
    pub base: String,
    /// Head commit object ID.
    #[facet(args::named)]
    pub head: String,
    /// Optional merge base object ID.
    #[facet(args::named)]
    pub merge_base: Option<String>,
    /// Expected session revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl SessionUpdateComparisonArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = SessionUpdateComparisonOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<SessionUpdateComparisonRequest> {
        Ok(SessionUpdateComparisonRequest {
            session_id: SessionId::parse(self.session)?,
            base: GitObjectId::parse(self.base)?,
            head: GitObjectId::parse(self.head)?,
            merge_base: self.merge_base.map(GitObjectId::parse).transpose()?,
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}
