use super::DiffLine;
use facet::Facet;

/// Zero-based indices into the unified lines. Context occupies both
/// columns with the same source index. A missing side renders as a gap.
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
pub struct DiffRow {
    pub base_index: Option<usize>,
    pub head_index: Option<usize>,
}

impl DiffRow {
    /// Align the two ordered sequences without duplicating source text.
    /// Unchanged rows are mandatory synchronization points. Where available,
    /// inline counterparts keep inserted lines from shifting their neighbors.
    #[must_use]
    pub fn align(lines: &[DiffLine]) -> Vec<Self> {
        let mut base = lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| l.base_line.map(|n| (i, n)))
            .peekable();
        let mut head = lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| l.head_line.map(|n| (i, n)))
            .peekable();
        let mut result = Vec::with_capacity(lines.len());
        loop {
            let (take_base, take_head) = match (base.peek().copied(), head.peek().copied()) {
                (None, None) => break,
                (Some(_), None) => (true, false),
                (None, Some(_)) => (false, true),
                (Some((i, _)), Some((j, _))) if i == j => (true, true),
                (Some((i, n)), Some((j, m))) => {
                    let wait_base = lines[i].head_line.is_some()
                        || lines[i]
                            .inline
                            .as_ref()
                            .is_some_and(|pair| pair.counterpart_line > m);
                    let wait_head = lines[j].base_line.is_some()
                        || lines[j]
                            .inline
                            .as_ref()
                            .is_some_and(|pair| pair.counterpart_line > n);
                    // A malformed caller-provided pair must still make progress.
                    (!wait_base || wait_head, !wait_head)
                }
            };
            result.push(Self {
                base_index: if take_base {
                    base.next().map(|(i, _)| i)
                } else {
                    None
                },
                head_index: if take_head {
                    head.next().map(|(i, _)| i)
                } else {
                    None
                },
            });
        }
        result
    }
}
