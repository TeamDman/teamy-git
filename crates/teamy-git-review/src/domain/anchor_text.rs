use super::AnchorResolutionError;
use super::BlobId;
use super::ByteRange;
use super::ComparisonIdentity;
use super::DiffSide;
use super::RepoRelativePath;
use super::ReviewAnchor;
use super::ReviewSource;

/// The file identity comes from the comparison entry. A rename has the
/// same review path on both sides and records its previous name separately.
pub(crate) struct AnchorText<'a> {
    pub path: &'a RepoRelativePath,
    pub old_path: Option<&'a RepoRelativePath>,
    pub side: DiffSide,
    pub blob_id: &'a BlobId,
    pub text: &'a str,
}

impl AnchorText<'_> {
    pub fn resolve(
        &self,
        source: ReviewSource,
        comparison: ComparisonIdentity,
        byte_range: ByteRange,
    ) -> Result<ReviewAnchor, AnchorResolutionError> {
        let text = self.text;
        let raw =
            byte_range
                .slice_utf8(text)
                .map_err(|e| AnchorResolutionError::InvalidByteRange {
                    detail: e.to_string(),
                })?;
        let before = text.ceil_char_boundary(byte_range.start.saturating_sub(64));
        let after = text.floor_char_boundary(byte_range.end.saturating_add(64).min(text.len()));
        Ok(ReviewAnchor {
            source,
            comparison,
            path: self.path.clone(),
            old_path: self.old_path.cloned(),
            side: self.side,
            blob_id: self.blob_id.clone(),
            byte_range,
            rendered_quote: raw.to_owned(),
            raw_source_slice: raw.to_owned(),
            context_before: text[before..byte_range.start].to_owned(),
            context_after: text[byte_range.end..after].to_owned(),
        })
    }
}
