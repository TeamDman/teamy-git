use crate::cli::output::CliOutput;
use crate::domain::DiffSide;
use crate::domain::LineRange;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::FilesPreviewOperation;
use crate::operations::FilesPreviewRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::PathBuf;

/// Read an immutable text file or a linked reference. Output includes source text.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesPreviewArgs {
    /// Review session ID.
    #[facet(args::named)]
    pub session: String,
    /// Pinned side of a direct path. Base reads the merge base. Defaults to head.
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// File at that commit, or the changed Markdown file containing --link.
    #[facet(args::named)]
    pub path: String,
    /// Follow a numbered Markdown link from files links.
    #[facet(args::named)]
    pub link: Option<usize>,
    /// Local repository containing a linked GitHub commit. Otherwise use workspace repositories.
    #[facet(args::named)]
    pub repo: Option<String>,
    /// First line to focus, starting at one. Omit with --link.
    #[facet(args::named)]
    pub line: Option<usize>,
    /// Last line to focus, inclusive. Requires --line.
    #[facet(args::named)]
    pub end_line: Option<usize>,
    /// Return this much context around the focus or first line. Omit for the full file.
    #[facet(args::named)]
    pub context: Option<usize>,
    /// Include syntax spans.
    #[facet(args::named, default)]
    pub syntax: bool,
    /// Require this saved session revision.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
}

impl FilesPreviewArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        eyre::ensure!(
            self.end_line.is_none() || self.line.is_some(),
            "--end-line requires --line"
        );
        eyre::ensure!(
            self.repo
                .as_ref()
                .is_none_or(|value| !value.trim().is_empty()),
            "expected a repository path"
        );
        let lines = self
            .line
            .map(|start| LineRange::new(start, self.end_line.unwrap_or(start)))
            .transpose()?;
        Ok(CliOutput::facet(FilesPreviewOperation::execute(
            &SessionStore::new(AppHome::resolve()?),
            FilesPreviewRequest {
                session_id: SessionId::parse(self.session)?,
                path: RepoRelativePath::parse(self.path)?,
                link: self.link,
                side: self.side.unwrap_or_default(),
                repo: self.repo.map(PathBuf::from),
                lines,
                context: self.context,
                syntax: self.syntax,
                if_revision: self.if_revision.map(Revision::new).transpose()?,
            },
        )?))
    }
}
