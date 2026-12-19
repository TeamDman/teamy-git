use super::ChangedFileReport;
use facet::Facet;

/// Partition of the matching paths before applying the content selection.
/// Banner and endings are disjoint and sum to equivalent.
#[derive(Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
pub struct ContentCounts {
    pub total: usize,
    pub other: usize,
    pub equivalent: usize,
    pub banner: usize,
    pub endings: usize,
}

impl ContentCounts {
    pub fn record(&mut self, file: &ChangedFileReport) {
        self.total += 1;
        if let Some(detail) = file.text_equivalence {
            self.equivalent += 1;
            if detail.banner_side.is_some() {
                self.banner += 1;
            } else {
                self.endings += 1;
            }
        } else {
            self.other += 1;
        }
    }
}

impl<'a> FromIterator<&'a ChangedFileReport> for ContentCounts {
    fn from_iter<I: IntoIterator<Item = &'a ChangedFileReport>>(iter: I) -> Self {
        let mut result = Self::default();
        for file in iter {
            result.record(file);
        }
        result
    }
}
