use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Hash, Copy)]
pub struct LineRange {
    pub start_line: usize,
    pub end_line: usize,
}

impl LineRange {
    /// # Errors
    /// Rejects zero-based or reversed inclusive ranges.
    pub fn new(start_line: usize, end_line: usize) -> eyre::Result<Self> {
        eyre::ensure!(
            start_line > 0 && start_line <= end_line,
            "invalid line range"
        );
        Ok(Self {
            start_line,
            end_line,
        })
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.end_line - self.start_line + 1
    }

    #[must_use]
    pub fn contains_line(&self, line: usize) -> bool {
        (self.start_line..=self.end_line).contains(&line)
    }
}
