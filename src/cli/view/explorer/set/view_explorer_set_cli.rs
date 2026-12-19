use super::ExplorerVisibilityArg;
use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ViewSetExplorerOperation;
use crate::operations::ViewSetExplorerRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Show or hide the file explorer.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewExplorerSetArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    /// Explorer visibility (show or hide).
    #[facet(args::named)]
    pub visibility: ExplorerVisibilityArg,
    /// Expected view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl ViewExplorerSetArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = ViewSetExplorerOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<ViewSetExplorerRequest> {
        Ok(ViewSetExplorerRequest {
            session_id: SessionId::parse(self.session)?,
            view_id: self
                .view
                .map(ViewId::parse)
                .transpose()?
                .unwrap_or_else(ViewId::default_view),
            visible: matches!(self.visibility, ExplorerVisibilityArg::Show),
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}
