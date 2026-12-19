use crate::domain::DiffRow;

/// A paint row references immutable unified line indices. A gap covers
/// unchanged rows only, with its end excluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DisplayRow {
    Unified(usize),
    Split(DiffRow),
    Gap { start: usize, end: usize },
}

impl DisplayRow {
    pub(super) fn source(self) -> Option<usize> {
        match self {
            Self::Unified(i) => Some(i),
            Self::Split(pair) => pair.head_index.or(pair.base_index),
            Self::Gap { .. } => None,
        }
    }
}
