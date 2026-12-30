use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::ReviewFilePath;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Resolve a reviewed file to its logical path and available folder location.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesPathArgs {
    /// Review session ID.
    #[facet(args::named)]
    pub session: String,
    /// Changed path in the pinned review.
    #[facet(args::named)]
    pub path: String,
}

impl FilesPathArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        Ok(CliOutput::facet(ReviewFilePath::execute(
            &store,
            &SessionId::parse(self.session)?,
            &RepoRelativePath::parse(self.path)?,
        )?)
        .prefer_json())
    }
}
