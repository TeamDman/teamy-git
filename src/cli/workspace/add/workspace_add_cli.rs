use crate::cli::output::CliOutput;
use crate::operations::WorkspaceOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Add folders to the local workspace.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WorkspaceAddArgs {
    /// Path to a folder. Repeat for several roots.
    #[facet(args::named, default)]
    pub root: Vec<String>,
}

impl WorkspaceAddArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        Ok(CliOutput::facet(WorkspaceOperation::add(
            &store, &self.root,
        )?))
    }
}
