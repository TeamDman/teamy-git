use super::GitReviewError;
use crate::domain::BaseDeletionIndicator;
use crate::domain::EolMode;
use crate::domain::LineRange;
use gix::bstr::ByteSlice;
use gix::diff::blob::Algorithm;
use gix::diff::blob::InternedInput;
use gix::diff::blob::diff_with_slider_heuristics;
use std::borrow::Cow;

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
        Self::aligned(base, head, EolMode::Exact)
    }

    // Transform only the inputs to gix. Line indices still address the
    // unmodified blobs used by the reader, syntax parser and draft editor.
    pub(crate) fn aligned(base: &[u8], head: &[u8], eol: EolMode) -> Result<Self, GitReviewError> {
        let mut summary = Self::default();
        if base == head || base.contains(&0) || head.contains(&0) {
            return Ok(summary);
        }
        // An empty side means exactly one run. Avoid building token tables
        // and running a diff over every line of generated source files.
        if base.is_empty() || head.is_empty() {
            let text = if base.is_empty() { head } else { base };
            let lines = LineRange::new(1, text.lines_with_terminator().count())
                .map_err(|e| GitReviewError::invalid(e.to_string()))?;
            if base.is_empty() {
                summary.added_lines.push(lines);
            } else {
                summary.deletions.push(BaseDeletionIndicator {
                    head_anchor_line: 0,
                    base_lines: lines,
                    deleted_line_count: lines.line_count(),
                });
            }
            return Ok(summary);
        }
        let before = Self::keys(base, eol);
        let after = Self::keys(head, eol);
        if !eol.is_exact() && before == after {
            return Ok(summary);
        }
        let input = InternedInput::new(before.as_ref(), after.as_ref());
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

    fn keys(text: &[u8], eol: EolMode) -> Cow<'_, [u8]> {
        if eol == EolMode::IgnoreCrlf && text.find(b"\r\n").is_some() {
            Cow::Owned(text.replace(b"\r\n", b"\n"))
        } else {
            Cow::Borrowed(text)
        }
    }
}

#[test]
fn one_sided_files_preserve_line_endings_and_binary_rules() {
    for (text, expected) in [
        (b"\n".as_slice(), 1),
        (b"a", 1),
        (b"a\r\n", 1),
        (b"a\rb", 1),
        (b"a\n\n", 2),
        (b"a\r\n\xff", 2),
    ] {
        let range = LineRange::new(1, expected).unwrap();
        let added = FileHunkSummary::compare(b"", text).unwrap();
        assert_eq!(added.added_lines, [range]);
        assert_eq!(added.deletions, []);
        let deleted = FileHunkSummary::compare(text, b"").unwrap();
        assert_eq!(deleted.added_lines, []);
        assert_eq!(
            deleted.deletions,
            [BaseDeletionIndicator {
                head_anchor_line: 0,
                base_lines: range,
                deleted_line_count: expected
            }]
        );
    }
    for (a, b) in [
        (b"".as_slice(), b"".as_slice()),
        (b"", b"a\0b"),
        (b"a\0b", b""),
    ] {
        assert_eq!(
            FileHunkSummary::compare(a, b).unwrap(),
            FileHunkSummary::default()
        );
    }
}
