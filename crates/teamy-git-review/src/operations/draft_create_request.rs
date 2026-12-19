use crate::domain::BlobId;
use crate::domain::ByteRange;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use core::fmt;
use facet::Facet;

#[derive(Clone, Facet, PartialEq, Eq)]
pub struct DraftCreateRequest {
    pub session_id: SessionId,
    pub path: RepoRelativePath,
    #[facet(default)]
    pub side: DiffSide,
    pub blob_id: BlobId,
    pub byte_range: ByteRange,
    pub rendered_quote: Option<String>,
    pub body: String,
    pub expected_revision: Revision,
}

impl fmt::Debug for DraftCreateRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DraftCreateRequest")
            .field("session_id", &self.session_id)
            .field("path", &self.path)
            .field("side", &self.side)
            .field("blob_id", &self.blob_id)
            .field("byte_range", &self.byte_range)
            .field(
                "rendered_quote",
                &format_args!(
                    "<redacted: {} bytes>",
                    self.rendered_quote.as_ref().map_or(0, String::len)
                ),
            )
            .field(
                "body",
                &format_args!("<redacted: {} bytes>", self.body.len()),
            )
            .field("expected_revision", &self.expected_revision)
            .finish()
    }
}
