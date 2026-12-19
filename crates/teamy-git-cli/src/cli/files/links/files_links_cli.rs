use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::FilesLinksOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;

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
    /// Verify local paths, headings and pinned code citations without accessing the network.
    #[facet(args::named, default)]
    pub check: bool,
    /// Look up cited GitHub commits only in this local repository. Requires --check.
    #[facet(args::named)]
    pub repo: Option<String>,
}

impl FilesLinksArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        eyre::ensure!(self.check || self.repo.is_none(), "--repo requires --check");
        let repo = self.repo.as_deref().map(Path::new);
        eyre::ensure!(
            !self.repo.as_deref().is_some_and(|r| r.trim().is_empty()),
            "expected a local repository path"
        );
        let session = SessionId::parse(self.session)?;
        let path = RepoRelativePath::parse(self.path)?;
        let store = SessionStore::new(AppHome::resolve()?);
        let report = if self.check {
            FilesLinksOperation::check(&store, &session, &path, repo)?
        } else {
            FilesLinksOperation::execute(&store, &session, &path)?
        };
        Ok(CliOutput::facet(report))
    }
}
