use crate::cli::output::CliOutput;
use crate::domain::DraftId;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::DraftDeleteOperation;
use crate::operations::DraftDeleteRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Remove a local draft.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct DraftDeleteArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Draft ID.
    #[facet(args::named)]
    pub draft: String,
    /// Expected session revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl DraftDeleteArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = DraftDeleteOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<DraftDeleteRequest> {
        Ok(DraftDeleteRequest {
            session_id: SessionId::parse(self.session)?,
            draft_id: DraftId::parse(self.draft)?,
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}
