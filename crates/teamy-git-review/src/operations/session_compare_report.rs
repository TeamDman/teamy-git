use super::ComparedPath;
use super::ComparedSession;
use super::DifferenceCounts;
use crate::domain::CompareFilter;
use crate::domain::ReviewStatus;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct SessionCompareReport {
    pub sessions: Vec<ComparedSession>,
    pub file_count: usize,
    pub distinct_changes: usize,
    pub reviewed_changes: usize,
    pub total_paths: usize,
    pub common_paths: usize,
    pub subset_paths: usize,
    pub unique_paths: usize,
    pub different_paths: usize,
    pub differences: DifferenceCounts,
    pub filter: CompareFilter,
    pub matching_paths: usize,
    pub offset: usize,
    pub paths: Vec<ComparedPath>,
    pub provenance: StateProvenance,
}

impl SessionCompareReport {
    /// Apply filters to whole paths after grouping. Seeing one matching
    /// variant should keep all other versions of the path available.
    #[must_use]
    pub fn matching(&self, filter: &CompareFilter) -> Vec<usize> {
        let path_filter = filter.paths();
        let matches = path_filter.predicate();
        self.paths
            .iter()
            .enumerate()
            .filter_map(|(i, group)| {
                if filter.overlap.is_some_and(|want| want != group.overlap)
                    || filter
                        .difference
                        .is_some_and(|want| Some(want) != group.difference)
                {
                    return None;
                }
                group
                    .variants
                    .iter()
                    .any(|v| {
                        (!filter.unseen || v.reviewed_in.is_empty())
                            && matches(
                                &group.path,
                                v.old_path.as_ref(),
                                v.change_kind,
                                ReviewStatus::Pending,
                            )
                    })
                    .then_some(i)
            })
            .collect()
    }
}
