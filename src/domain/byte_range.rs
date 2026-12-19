use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Hash, Copy)]
pub struct ByteRange {
    pub start: usize,
    pub end: usize,
}

impl ByteRange {
    /// # Errors
    /// Rejects empty or reversed half-open ranges.
    pub fn new(start: usize, end: usize) -> eyre::Result<Self> {
        eyre::ensure!(start < end, "expected a nonempty byte range");
        Ok(Self { start, end })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start >= self.end
    }

    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    #[must_use]
    pub fn contains_range(&self, inner: &Self) -> bool {
        self.start <= inner.start && inner.end <= self.end
    }

    /// # Errors
    /// Rejects empty, invalid, out-of-bounds or split UTF-8 slices.
    pub fn slice_utf8<'a>(&self, source: &'a str) -> eyre::Result<&'a str> {
        source
            .get(self.start..self.end)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| eyre::eyre!("invalid UTF-8 range {self:?} for {} bytes", source.len()))
    }
}

#[test]
fn checks_boundaries() {
    for (start, end) in [(0, 1), (1, 2), (0, 3), (1, 1)] {
        let _ = ByteRange { start, end }.slice_utf8("é").unwrap_err();
    }
}
