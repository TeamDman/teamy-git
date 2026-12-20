use super::ComparedMethodChange;
use crate::domain::MethodCoverage;
use crate::domain::MethodKey;
use crate::domain::SessionId;
use facet::Facet;

/// A shared identity can have different kinds of changes across builds.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ComparedMethod {
    #[facet(flatten)]
    pub method: MethodKey,
    /// Readable type names, qualified on collision. Only method.descriptor is authoritative.
    pub signature: String,
    pub coverage: MethodCoverage,
    pub changes: Vec<ComparedMethodChange>,
}

impl ComparedMethod {
    #[must_use]
    pub fn change_in(&self, id: &SessionId) -> Option<&ComparedMethodChange> {
        self.changes.iter().find(|change| change.session_id == *id)
    }

    pub(super) fn matches(&self, words: &[&str]) -> bool {
        if words.is_empty() {
            return true;
        }
        let name = format!(
            "{}{} {}",
            self.method.name, self.method.descriptor, self.signature
        )
        .to_lowercase();
        let terms: Vec<_> = words
            .iter()
            .copied()
            .filter(|w| !name.contains(*w))
            .collect();
        terms.is_empty()
            || self.changes.iter().any(|c| {
                let label = c.code_changes.search_labels(c.kind).to_lowercase();
                terms.iter().all(|w| label.contains(*w))
            })
    }
}
