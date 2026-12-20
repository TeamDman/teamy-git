use crate::cli::output::CliOutput;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::FilesBrowseOperation;
use crate::operations::FilesBrowseRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Browse either pinned tree, including unchanged Git files.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesBrowseArgs {
    /// Saved review session.
    #[facet(args::named)]
    pub session: String,
    /// Start at the head (default) or the comparison's merge base.
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// Subdirectory relative to the review root.
    #[facet(args::named)]
    pub directory: Option<String>,
    /// Search paths under this directory for all words. Implies --recursive.
    #[facet(args::named)]
    pub query: Option<String>,
    /// List regular files in subdirectories too.
    #[facet(args::named, default)]
    pub recursive: bool,
    /// Skip this many matching entries.
    #[facet(args::named, default)]
    pub offset: usize,
    /// Number of entries to return, from 1 to 1000. Defaults to 100.
    #[facet(args::named)]
    pub limit: Option<usize>,
}

impl FilesBrowseArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(FilesBrowseOperation::execute(
            &SessionStore::new(AppHome::resolve()?),
            FilesBrowseRequest {
                session_id: SessionId::parse(self.session)?,
                side: self.side.unwrap_or_default(),
                directory: self.directory.map(RepoRelativePath::parse).transpose()?,
                query: self.query.unwrap_or_default(),
                recursive: self.recursive,
                offset: self.offset,
                limit: self.limit.unwrap_or(FilesBrowseOperation::PAGE_SIZE),
            },
        )?))
    }
}
