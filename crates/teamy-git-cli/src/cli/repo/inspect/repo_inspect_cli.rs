use crate::cli::output::CliOutput;
use crate::domain::RevisionKind;
use crate::operations::RepoInspectOperation;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;

/// List branches, tags and a page of first-parent commits.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct RepoInspectArgs {
    /// Local repository or a directory inside it.
    #[facet(args::named)]
    pub repo: String,
    /// Starting revision, or next from the previous page (defaults to HEAD).
    #[facet(args::named)]
    pub from: Option<String>,
    /// Number of commits per page (defaults to 25).
    #[facet(args::named)]
    pub limit: Option<usize>,
    /// Restrict results to branches, tags, remotes or commits.
    #[facet(args::named)]
    pub kind: Option<RevisionKind>,
    /// Match every word in a full ref name or in a commit ID, subject and author on this page.
    #[facet(args::named)]
    pub query: Option<String>,
}

impl RepoInspectArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(
            RepoInspectOperation::execute(
                Path::new(&self.repo),
                self.from.as_deref().unwrap_or("HEAD"),
                self.limit.unwrap_or(RepoInspectOperation::PAGE_SIZE),
            )?
            .filtered(
                self.kind.unwrap_or_default(),
                self.query.as_deref().unwrap_or(""),
            ),
        ))
    }
}
