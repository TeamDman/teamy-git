use crate::cli::output::CliOutput;
use crate::domain::FileChangeKind;
use crate::domain::FileFilter;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use crate::operations::FilesListOperation;
use crate::operations::FilesListRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// List changed files and whether they support draft anchors.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesListArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Match all words against the current or previous path, ignoring case.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Limit to added, modified, renamed or deleted files.
    #[facet(args::named)]
    pub kind: Option<FileChangeKind>,
    /// Limit to pending or reviewed paths.
    #[facet(args::named)]
    pub status: Option<ReviewStatus>,
}

impl FilesListArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let request = FilesListRequest {
            session_id: SessionId::parse(self.session)?,
        };
        let filter = FileFilter {
            query: self.query.unwrap_or_default(),
            kind: self.kind,
            status: self.status,
        };
        let report = FilesListOperation::filtered(&store, request, &filter)?;
        Ok(CliOutput::facet(report))
    }
}
