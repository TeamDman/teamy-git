use crate::cli::output::CliOutput;
use crate::operations::RepoListOperation;
use crate::operations::WorkspaceOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

/// List checkout paths by Git marker, without reading history.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct RepoListArgs {
    /// Read markers under each explicit directory instead of the published index.
    #[facet(args::named, default)]
    pub root: Vec<String>,
    /// Use the roots registered with workspace add.
    #[facet(args::named, default)]
    pub workspace: bool,
    /// Require all space-separated terms to occur in the path.
    #[facet(args::named)]
    pub query: Option<String>,
}

impl RepoListArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let roots = WorkspaceOperation::roots(&store, self.workspace, self.root)?;
        Ok(CliOutput::facet(RepoListOperation::execute(
            roots,
            self.query.as_deref().unwrap_or_default(),
            cancel,
        )?))
    }
}
