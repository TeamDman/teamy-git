use super::GitReviewError;
use crate::domain::BaseDeletionIndicator;
use crate::domain::LineRange;
use gix::diff::blob::Algorithm;
use gix::diff::blob::InternedInput;
use gix::diff::blob::diff_with_slider_heuristics;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileHunkSummary {
    pub added_lines: Vec<LineRange>,
    pub deletions: Vec<BaseDeletionIndicator>,
}

impl FileHunkSummary {
    /// Compare raw lines, preserving CRLF, the final newline and invalid UTF-8.
    /// Git-style line numbers are inclusive and one-based. Deletions sit after
    /// the last unchanged head line (zero for a deletion at the very start).
    ///
    /// # Errors
    /// Returns an error if line numbers cannot be represented in the review.
    pub fn compare(base: &[u8], head: &[u8]) -> Result<Self, GitReviewError> {
        let mut summary = Self::default();
        if base == head || base.contains(&0) || head.contains(&0) {
            return Ok(summary);
        }
        let input = InternedInput::new(base, head);
        let diff = diff_with_slider_heuristics(Algorithm::Myers, &input);
        for hunk in diff.hunks() {
            let anchor = hunk.after.start as usize;
            if !hunk.after.is_empty() {
                summary.added_lines.push(
                    LineRange::new(anchor + 1, hunk.after.end as usize)
                        .map_err(|e| GitReviewError::invalid(e.to_string()))?,
                );
            }
            if !hunk.before.is_empty() {
                let base_lines =
                    LineRange::new(hunk.before.start as usize + 1, hunk.before.end as usize)
                        .map_err(|e| GitReviewError::invalid(e.to_string()))?;
                summary.deletions.push(BaseDeletionIndicator {
                    head_anchor_line: anchor,
                    base_lines,
                    deleted_line_count: base_lines.line_count(),
                });
            }
        }
        Ok(summary)
    }
}
