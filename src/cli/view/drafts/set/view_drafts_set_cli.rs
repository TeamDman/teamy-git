use crate::cli::output::CliOutput;
use crate::cli::view::explorer::set::ExplorerVisibilityArg;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ViewSetDraftsOperation;
use crate::operations::ViewSetDraftsRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Show or hide the drafts panel.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewDraftsSetArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    /// Drafts panel visibility (show or hide).
    #[facet(args::named)]
    pub visibility: ExplorerVisibilityArg,
    /// Expected view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl ViewDraftsSetArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = ViewSetDraftsOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<ViewSetDraftsRequest> {
        Ok(ViewSetDraftsRequest {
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
