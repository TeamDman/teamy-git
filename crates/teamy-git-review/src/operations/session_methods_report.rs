use super::ComparedMethod;
use super::MethodTarget;
use crate::domain::MethodCoverage;
use crate::domain::MethodKey;
use crate::domain::RepoRelativePath;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct SessionMethodsReport {
    pub path: RepoRelativePath,
    pub targets: Vec<MethodTarget>,
    pub changed_classes: usize,
    pub method_changes: usize,
    pub total_methods: usize,
    pub every_count: usize,
    pub matching_methods: usize,
    pub offset: usize,
    pub methods: Vec<ComparedMethod>,
    pub provenance: StateProvenance,
}

impl SessionMethodsReport {
    #[must_use]
    pub fn matching(&self, query: &str, coverage: Option<MethodCoverage>) -> Vec<usize> {
        let lower = query.to_lowercase();
        let words: Vec<_> = lower.split_whitespace().collect();
        self.methods
            .iter()
            .enumerate()
            .filter(|(_, m)| coverage.is_none_or(|c| c == m.coverage) && m.matches(&words))
            .map(|(i, _)| i)
            .collect()
    }

    #[must_use]
    pub fn find(&self, key: &MethodKey) -> Option<&ComparedMethod> {
        self.methods.iter().find(|m| m.method == *key)
    }
}
