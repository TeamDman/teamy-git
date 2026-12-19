use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::FilesDefinitionsOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Find exact declarations in changed head files or list a single file’s symbols.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesDefinitionsArgs {
    /// Session whose pinned head blobs should be searched.
    #[facet(args::named)]
    pub session: String,
    /// Exact, case-sensitive symbol name. Omit with --path for a file outline.
    #[facet(args::named)]
    pub symbol: Option<String>,
    /// Search just this changed path.
    #[facet(args::named)]
    pub path: Option<String>,
}

impl FilesDefinitionsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(FilesDefinitionsOperation::execute(
            &SessionStore::new(AppHome::resolve()?),
            SessionId::parse(self.session)?,
            self.symbol,
            self.path.map(RepoRelativePath::parse).transpose()?,
        )?))
    }
}
