use super::ReviewedRevision;
use super::TestCase;
use facet::Facet;

#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct TestDiscovery {
    pub provider: String,
    pub revision: ReviewedRevision,
    pub projection: String,
    pub repo_root: String,
    pub project_root: String,
    pub toolchain_sha256: String,
    pub reviewed_sha256: String,
    pub working_sha256: String,
    pub working_tree_differs: bool,
    pub sfm_executable: Option<String>,
    pub catalog_entries: Vec<String>,
    pub tests: Vec<TestCase>,
    pub logs: Vec<String>,
    pub warnings: Vec<String>,
    pub blocked_reason: Option<String>,
}

impl TestDiscovery {
    /// Return a comma-separated filter matching all discovered candidates, if any.
    #[must_use]
    pub fn default_filter(&self) -> Option<String> {
        match self.tests.as_slice() {
            [] => None,
            [only] => Some(only.id.clone()),
            many => Some(
                many.iter()
                    .map(|case| case.id.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
            ),
        }
    }
}
