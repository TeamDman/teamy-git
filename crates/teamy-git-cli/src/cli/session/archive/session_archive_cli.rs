use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::operations::WorkspaceOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SessionArchiveArgs {
    /// Saved review ID.
    #[facet(args::named)]
    pub session: String,
    /// Restore an archived review to the recent list.
    #[facet(args::named, default)]
    pub restore: bool,
}
impl SessionArchiveArgs {
    /// # Errors
    /// Propagates invalid session or metadata errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(WorkspaceOperation::set_archived(
            &SessionStore::new(AppHome::resolve()?),
            &SessionId::parse(self.session)?,
            !self.restore,
        )?))
    }
}
