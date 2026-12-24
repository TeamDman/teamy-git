use crate::cli::output::CliOutput;
use crate::operations::WorkspaceOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct RecentFoldersListArgs;

impl RecentFoldersListArgs {
    /// # Errors
    /// Propagates metadata read errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(WorkspaceOperation::recent_list(
            &SessionStore::new(AppHome::resolve()?),
        )?))
    }
}
