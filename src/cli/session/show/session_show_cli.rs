use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::operations::SessionShowOperation;
use crate::operations::SessionShowRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Show the comparison, views and draft summaries.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SessionShowArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
}

impl SessionShowArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = SessionShowOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<SessionShowRequest> {
        Ok(SessionShowRequest {
            session_id: SessionId::parse(self.session)?,
        })
    }
}
