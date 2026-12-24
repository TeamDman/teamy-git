use crate::cli::output::CliOutput;
use crate::operations::WorkspaceOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct RecentFoldersRemoveArgs {
    /// Folder path; repeat for several paths.
    #[facet(args::named, default)]
    pub path: Vec<String>,
}
impl RecentFoldersRemoveArgs {
    /// # Errors
    /// Propagates invalid paths or metadata errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(WorkspaceOperation::recent_remove(
            &SessionStore::new(AppHome::resolve()?),
            &self.path,
        )?))
    }
}
