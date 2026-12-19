use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::operations::DraftListOperation;
use crate::operations::DraftListRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// List draft summaries without private text.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct DraftListArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
}

impl DraftListArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = DraftListOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<DraftListRequest> {
        Ok(DraftListRequest {
            session_id: SessionId::parse(self.session)?,
        })
    }
}
