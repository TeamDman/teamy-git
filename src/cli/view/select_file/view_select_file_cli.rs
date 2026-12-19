use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ViewSelectFileOperation;
use crate::operations::ViewSelectFileRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Select a changed file in a saved view.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewSelectFileArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    /// Repository-relative file path.
    #[facet(args::named)]
    pub path: String,
    /// Expected view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl ViewSelectFileArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = ViewSelectFileOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<ViewSelectFileRequest> {
        Ok(ViewSelectFileRequest {
            session_id: SessionId::parse(self.session)?,
            view_id: self
                .view
                .map(ViewId::parse)
                .transpose()?
                .unwrap_or_else(ViewId::default_view),
            path: RepoRelativePath::parse(self.path)?,
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}
