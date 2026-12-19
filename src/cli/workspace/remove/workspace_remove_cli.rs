use crate::cli::output::CliOutput;
use crate::operations::WorkspaceOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Forget folders without changing their contents.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WorkspaceRemoveArgs {
    /// Path to a folder. Repeat for several roots.
    #[facet(args::named, default)]
    pub root: Vec<String>,
}

impl WorkspaceRemoveArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        Ok(CliOutput::facet(WorkspaceOperation::remove(
            &store, &self.root,
        )?))
    }
}
