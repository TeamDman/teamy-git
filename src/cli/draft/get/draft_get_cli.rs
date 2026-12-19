use crate::cli::output::CliOutput;
use crate::domain::DraftId;
use crate::domain::SessionId;
use crate::operations::DraftGetOperation;
use crate::operations::DraftGetRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Reveal a private draft body and its full source anchor.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct DraftGetArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Draft ID.
    #[facet(args::named)]
    pub draft: String,
}

impl DraftGetArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = DraftGetOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<DraftGetRequest> {
        Ok(DraftGetRequest {
            session_id: SessionId::parse(self.session)?,
            draft_id: DraftId::parse(self.draft)?,
        })
    }
}
