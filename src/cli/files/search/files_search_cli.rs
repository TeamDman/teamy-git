use crate::cli::output::CliOutput;
use crate::domain::DiffSide;
use crate::domain::FileChangeKind;
use crate::domain::FileFilter;
use crate::domain::FindOptions;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SearchOptions;
use crate::domain::SessionId;
use crate::operations::FilesSearchOperation;
use crate::operations::FilesSearchRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Search literal text across the source rows of filtered files.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesSearchArgs {
    /// Pinned session ID.
    #[facet(args::named)]
    pub session: String,
    /// Limit the search to this file.
    #[facet(args::named)]
    pub path: Option<String>,
    /// Restrict file paths as in files list.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Limit to added, modified, renamed or deleted files.
    #[facet(args::named)]
    pub kind: Option<FileChangeKind>,
    /// Limit to pending or reviewed files.
    #[facet(args::named)]
    pub status: Option<ReviewStatus>,
    /// Text to find. Treated literally in each source row.
    #[facet(args::named)]
    pub text: String,
    /// Match the letter case of the text.
    #[facet(args::named, default)]
    pub case_sensitive: bool,
    /// Skip matches inside longer identifiers.
    #[facet(args::named, default)]
    pub whole_word: bool,
    /// Search added and removed lines only.
    #[facet(args::named, default)]
    pub changes_only: bool,
    /// Only consider rows present on base or head.
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// Number of matching occurrences to skip.
    #[facet(args::named, default)]
    pub offset: usize,
    /// Matches to return, 1 to 1000. Defaults to 100.
    #[facet(args::named)]
    pub limit: Option<usize>,
}

impl FilesSearchArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let request = FilesSearchRequest {
            session_id: SessionId::parse(self.session)?,
            path: self.path.map(RepoRelativePath::parse).transpose()?,
            filter: FileFilter {
                query: self.query.unwrap_or_default(),
                kind: self.kind,
                status: self.status,
            },
            options: SearchOptions {
                find: FindOptions {
                    text: self.text,
                    case_sensitive: self.case_sensitive,
                    whole_word: self.whole_word,
                },
                changes_only: self.changes_only,
                side: self.side,
            },
            offset: self.offset,
            limit: self.limit.unwrap_or(FilesSearchOperation::PAGE_SIZE),
        };
        Ok(CliOutput::facet(FilesSearchOperation::execute(
            &store, request,
        )?))
    }
}
