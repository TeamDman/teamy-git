use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::TabAction;
use crate::domain::ViewId;
use crate::operations::ViewTabOperation;
use crate::operations::ViewTabRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Cycle or close file tabs without modifying drafts.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewTabArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    /// One of next, previous, preview, keep, close, close-others or close-all.
    #[facet(args::named)]
    pub action: String,
    /// Target of preview, keep, close or close-others (default is the selected tab).
    #[facet(args::named)]
    pub path: Option<String>,
    /// Expected view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl ViewTabArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        Ok(CliOutput::facet(ViewTabOperation::execute(
            &store,
            &ViewTabRequest {
                session_id: SessionId::parse(self.session)?,
                view_id: self
                    .view
                    .map(ViewId::parse)
                    .transpose()?
                    .unwrap_or_else(ViewId::default_view),
                action: TabAction::parse(&self.action, self.path)?,
                expected_revision: Revision::new(self.if_revision)?,
            },
        )?))
    }
}
