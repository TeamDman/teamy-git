use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::FilesLinksOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// List headings and link destinations in pinned Markdown. Output includes document text.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesLinksArgs {
    /// Review session ID.
    #[facet(args::named)]
    pub session: String,
    /// Path of the changed Markdown file.
    #[facet(args::named)]
    pub path: String,
}

impl FilesLinksArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(FilesLinksOperation::execute(
            &SessionStore::new(AppHome::resolve()?),
            &SessionId::parse(self.session)?,
            &RepoRelativePath::parse(self.path)?,
        )?))
    }
}
