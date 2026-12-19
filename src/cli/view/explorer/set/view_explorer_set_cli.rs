use super::ExplorerOptions;
use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ViewExplorerOperation;
use crate::operations::ViewExplorerRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Choose one explorer setting or change the folder tree.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewExplorerSetArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    /// Visibility, layout or folder adjustment.
    #[facet(flatten)]
    pub options: ExplorerOptions,
    /// Expected view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl ViewExplorerSetArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = ViewExplorerOperation::execute(&store, &self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<ViewExplorerRequest> {
        Ok(ViewExplorerRequest {
            session_id: SessionId::parse(self.session)?,
            view_id: self
                .view
                .map(ViewId::parse)
                .transpose()?
                .unwrap_or_else(ViewId::default_view),
            action: self.options.action()?,
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}
