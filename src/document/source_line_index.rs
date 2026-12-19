use crate::domain::ByteRange;
use crate::domain::LineRange;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLineIndex {
    lines: Vec<ByteRange>,
}

impl SourceLineIndex {
    #[must_use]
    pub fn new(source: &str) -> Self {
        let mut start = 0;
        let lines = source
            .split_inclusive('\n')
            .map(|line| {
                let end = start + line.len();
                let span = ByteRange { start, end };
                start = end;
                span
            })
            .collect();
        Self { lines }
    }

    /// Includes the terminator, if present.
    #[must_use]
    pub fn line_byte_range(&self, line_number: usize) -> Option<ByteRange> {
        self.lines.get(line_number.checked_sub(1)?).copied()
    }

    #[must_use]
    pub fn project_line_ranges(&self, ranges: &[LineRange]) -> Vec<ByteRange> {
        ranges
            .iter()
            .filter_map(|r| {
                let start = self.line_byte_range(r.start_line)?.start;
                let end = self.line_byte_range(r.end_line.min(self.line_count()))?.end;
                ByteRange::new(start, end).ok()
            })
            .collect()
    }

    #[must_use]
    pub fn line_for_byte(&self, byte_offset: usize) -> usize {
        self.lines
            .partition_point(|span| span.start <= byte_offset)
            .max(1)
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}

#[test]
fn mixed_endings() {
    let index = SourceLineIndex::new("é\r\n\nx");
    assert_eq!(index.line_count(), 3);
    assert_eq!(index.line_for_byte(3), 1);
    assert_eq!(index.line_for_byte(4), 2);
    assert_eq!(
        index.project_line_ranges(&[LineRange::new(2, 3).unwrap()]),
        [ByteRange { start: 4, end: 6 }]
    );
}
