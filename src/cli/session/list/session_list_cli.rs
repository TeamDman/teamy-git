use crate::cli::output::CliOutput;
use crate::operations::SessionListOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;

/// List saved sessions and draft counts.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SessionListArgs;
impl SessionListArgs {
    // Listing has no filters. The resolved store is the only input to this operation.
    fn into_request(self) -> eyre::Result<SessionStore> {
        let Self = self;
        Ok(SessionStore::new(AppHome::resolve()?))
    }

    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = self.into_request()?;
        let report = SessionListOperation::execute(&store)?;
        Ok(CliOutput::facet(report))
    }
}
