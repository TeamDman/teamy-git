use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ViewOpenOperation;
use crate::operations::ViewOpenRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Create a named view in a session.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewOpenArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// New view ID.
    #[facet(args::named)]
    pub view: String,
}

impl ViewOpenArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = ViewOpenOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<ViewOpenRequest> {
        Ok(ViewOpenRequest {
            session_id: SessionId::parse(self.session)?,
            view_id: ViewId::parse(self.view)?,
        })
    }
}
