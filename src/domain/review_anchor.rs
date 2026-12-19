use super::BlobId;
use super::ByteRange;
use super::ComparisonIdentity;
use super::DiffSide;
use super::RepoRelativePath;
use super::ReviewSource;
use core::fmt;
use facet::Facet;

#[derive(Clone, Facet, PartialEq, Eq)]
pub struct ReviewAnchor {
    pub source: ReviewSource,
    pub comparison: ComparisonIdentity,
    pub path: RepoRelativePath,
    pub old_path: Option<RepoRelativePath>,
    pub side: DiffSide,
    pub blob_id: BlobId,
    pub byte_range: ByteRange,
    pub rendered_quote: String,
    pub raw_source_slice: String,
    pub context_before: String,
    pub context_after: String,
}

impl fmt::Debug for ReviewAnchor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReviewAnchor")
            .field("source", &self.source)
            .field("comparison", &self.comparison)
            .field("path", &self.path)
            .field("old_path", &self.old_path)
            .field("side", &self.side)
            .field("blob_id", &self.blob_id)
            .field("byte_range", &self.byte_range)
            .field(
                "rendered_quote",
                &format_args!("<redacted: {} bytes>", self.rendered_quote.len()),
            )
            .field(
                "raw_source_slice",
                &format_args!("<redacted: {} bytes>", self.raw_source_slice.len()),
            )
            .field(
                "context_before",
                &format_args!("<redacted: {} bytes>", self.context_before.len()),
            )
            .field(
                "context_after",
                &format_args!("<redacted: {} bytes>", self.context_after.len()),
            )
            .finish()
    }
}
