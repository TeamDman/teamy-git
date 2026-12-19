use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::operations::FilesListOperation;
use crate::operations::FilesListRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// List changed files and whether they support draft anchors.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesListArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
}

impl FilesListArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = FilesListOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<FilesListRequest> {
        Ok(FilesListRequest {
            session_id: SessionId::parse(self.session)?,
        })
    }
}
