use crate::cli::draft_body_input::DraftBodyInput;
use crate::cli::output::CliOutput;
use crate::domain::BlobId;
use crate::domain::ByteRange;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::DraftCreateOperation;
use crate::operations::DraftCreateRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Anchor a draft to a pinned blob using exactly one body source.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct DraftCreateArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Repository-relative file path.
    #[facet(args::named)]
    pub path: String,
    /// Side of the comparison (head by default, base for removed text).
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// Blob object ID for the selected side.
    #[facet(args::named)]
    pub blob_id: String,
    /// Inclusive starting byte offset.
    #[facet(args::named)]
    pub byte_start: usize,
    /// Exclusive ending byte offset.
    #[facet(args::named)]
    pub byte_end: usize,
    /// Read UTF-8 text from this file instead of stdin.
    #[facet(args::named)]
    pub body_file: Option<String>,
    /// Read UTF-8 text from stdin instead of a file.
    #[facet(args::named, default)]
    pub body_stdin: bool,
    /// Expected session revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl DraftCreateArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = DraftCreateOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<DraftCreateRequest> {
        Ok(DraftCreateRequest {
            session_id: SessionId::parse(self.session)?,
            path: RepoRelativePath::parse(self.path)?,
            side: self.side.unwrap_or_default(),
            blob_id: BlobId::parse(self.blob_id)?,
            byte_range: ByteRange::new(self.byte_start, self.byte_end)?,
            rendered_quote: None,
            body: DraftBodyInput::read(self.body_file.as_deref(), self.body_stdin)?,
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}
