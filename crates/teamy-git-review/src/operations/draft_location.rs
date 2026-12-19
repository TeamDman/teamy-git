use crate::document::SourceLineIndex;
use crate::domain::ByteRange;
use crate::domain::DraftStaleness;
use crate::domain::LineRange;

/// Only a verified range gets a line number in the current comparison.
#[derive(Clone, Copy, Debug)]
pub(super) struct DraftLocation {
    pub staleness: DraftStaleness,
    pub lines: Option<LineRange>,
}

impl DraftLocation {
    pub fn without_lines(staleness: DraftStaleness) -> Self {
        Self {
            staleness,
            lines: None,
        }
    }

    pub fn verified(index: &SourceLineIndex, bytes: ByteRange) -> Self {
        Self {
            staleness: DraftStaleness::Fresh,
            lines: Some(LineRange {
                start_line: index.line_for_byte(bytes.start),
                // The exclusive end may be the start of a new line.
                end_line: index.line_for_byte(bytes.end - 1),
            }),
        }
    }
}

#[test]
fn line_ranges_include_only_the_lines_touched_by_the_selected_bytes() {
    let lines = SourceLineIndex::new("π\r\nx\n\nlast");
    for (start, end, first, last) in [
        (0, 4, 1, 1),
        (0, 5, 1, 2),
        (4, 6, 2, 2),
        (4, 7, 2, 3),
        (7, 11, 4, 4),
    ] {
        let bytes = ByteRange::new(start, end).unwrap();
        assert_eq!(
            DraftLocation::verified(&lines, bytes).lines,
            Some(LineRange::new(first, last).unwrap())
        );
    }
}
