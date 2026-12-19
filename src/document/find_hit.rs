use crate::domain::ByteRange;

/// Row is zero-based and column is one-based. Bytes are relative to the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FindHit {
    pub row: usize,
    pub bytes: ByteRange,
    pub column: usize,
}
