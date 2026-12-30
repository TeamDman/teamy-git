//! Read-only test planning is independent of a particular runner, shell and window.
//! Only a provider that can attest its runtime may return a runnable plan.
mod runtime;
mod sfm;
mod sfm_catalog;
mod sfm_projection;
#[cfg(test)]
mod tests;

use crate::domain::BlobId;
use crate::domain::GitObjectId;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
pub use runtime::DispatchMode;
pub use runtime::TestOutcome;
pub use runtime::TestReceipt;
pub use runtime::TestRequest;
pub use runtime::TestRuntime;
pub use runtime::TestWorld;
pub use sfm::SfmProvider;
pub use sfm_catalog::sfm_executable;
use sha2::Digest;
use sha2::Sha256;
use std::path::PathBuf;

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct ReviewedRevision {
    pub session: SessionId,
    pub path: RepoRelativePath,
    pub head: GitObjectId,
    pub blob: BlobId,
}

#[derive(Debug)]
pub struct ReviewedTestFile {
    pub revision: ReviewedRevision,
    pub folder: PathBuf,
    pub bytes: Vec<u8>,
}

impl ReviewedTestFile {
    /// # Errors
    /// Rejects non-folder inputs, deleted paths, missing snapshots and stale displayed pins.
    pub fn load(
        store: &SessionStore,
        session_id: &SessionId,
        path: &RepoRelativePath,
        displayed: Option<&ReviewedRevision>,
    ) -> eyre::Result<Self> {
        let session = store.load_session(session_id)?;
        let folders = session.source.folders.as_ref().ok_or_else(|| {
            eyre!("Test discovery requires an updated source folder, not a Git or archive snapshot")
        })?;
        let reader = GitReviewReader::open_source(&session.source)?;
        let file = reader
            .changed_entry(&session.comparison, path)?
            .ok_or_else(|| eyre!("Not a changed file in this comparison"))?;
        let blob = file
            .head_blob_id
            .ok_or_else(|| eyre!("Deleted files have no updated test source"))?;
        let bytes = reader.read_blob_bytes(&blob)?;
        let revision = ReviewedRevision {
            session: session_id.clone(),
            path: path.clone(),
            head: session.comparison.head,
            blob,
        };
        ensure!(
            displayed.is_none_or(|expected| expected == &revision),
            "The displayed review changed. Reload it before discovering tests"
        );
        Ok(Self {
            revision,
            folder: PathBuf::from(&folders.head),
            bytes,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct TestCase {
    pub id: String,
    pub evidence: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct TestDiscovery {
    pub provider: String,
    pub revision: ReviewedRevision,
    pub projection: String,
    pub project_root: String,
    pub toolchain_sha256: String,
    pub reviewed_sha256: String,
    pub working_sha256: String,
    pub catalog_entries: Vec<String>,
    pub tests: Vec<TestCase>,
    pub logs: Vec<String>,
    pub runtime_verified: bool,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct TestPlan {
    pub discovery: TestDiscovery,
    pub selected: Option<String>,
    pub next_step: String,
    pub can_run: bool,
    pub runtime: Option<TestRuntime>,
}

pub trait TestProvider {
    /// # Errors
    /// Rejects missing, ambiguous or inconsistent inputs.
    fn discover(&self, target: &ReviewedTestFile) -> eyre::Result<TestDiscovery>;

    /// Inspect one compatible existing client, without starting or changing it.
    /// # Errors
    /// Reject ambiguous candidates and untrusted or incomplete evidence.
    fn runtime(
        &self,
        _discovery: &TestDiscovery,
        _test: &str,
    ) -> eyre::Result<Option<TestRuntime>> {
        Ok(None)
    }

    /// # Errors
    /// Compare the entire request to the current runtime at acceptance. Never
    /// fall back to another client or a new launch if the target changed.
    fn dispatch(&self, request: &TestRequest<'_>) -> eyre::Result<TestReceipt>;
}

#[derive(Debug)]
pub struct TestRun;

impl TestRun {
    /// # Errors
    /// Requires a single exact candidate if a selector is supplied. Never pass filters,
    /// wildcards or class names through to a test engine.
    pub fn plan(
        provider: &impl TestProvider,
        target: &ReviewedTestFile,
        selected: Option<&str>,
    ) -> eyre::Result<TestPlan> {
        let mut discovery = provider.discover(target)?;
        // A discovery flag, static catalog or historical log is never proof.
        discovery.runtime_verified = false;
        ensure!(
            discovery.revision == target.revision,
            "Provider returned a different review revision"
        );
        ensure!(
            discovery.reviewed_sha256 == sha256(&target.bytes),
            "Provider source digest differs from the pinned review"
        );
        let tests = &discovery.tests;
        let stale = discovery.reviewed_sha256 != discovery.working_sha256;
        let selected = selected.or(match tests.as_slice() {
            [only] => Some(only.id.as_str()),
            _ => None,
        });
        let selected = match selected {
            // A stale source or unavailable catalog is the primary failure.
            // A previous test ID cannot be revalidated against absent evidence.
            _ if stale || (tests.is_empty() && discovery.blocked_reason.is_some()) => None,
            Some(id) => {
                ensure!(
                    !id.is_empty()
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b":_./-".contains(&b))
                        && tests.iter().filter(|case| case.id == id).count() == 1,
                    "The requested test is not an exact, unique candidate for this file"
                );
                Some(id.to_owned())
            }
            None => None,
        };
        let result = Self::checked_runtime(provider, &discovery, selected.as_deref());
        let (runtime, next_step) = match result {
            Ok(runtime) => (Some(runtime), "Ready for explicit dispatch".to_owned()),
            Err(error) => (None, error.to_string()),
        };
        discovery.runtime_verified = runtime.is_some();
        Ok(TestPlan {
            discovery,
            selected,
            next_step,
            can_run: runtime.is_some(),
            runtime,
        })
    }

    fn checked_runtime(
        provider: &impl TestProvider,
        discovery: &TestDiscovery,
        selected: Option<&str>,
    ) -> eyre::Result<TestRuntime> {
        ensure!(
            discovery.reviewed_sha256 == discovery.working_sha256,
            "Source changed since the review. Refresh the comparison first"
        );
        if let Some(reason) = &discovery.blocked_reason {
            eyre::bail!("{reason}");
        }
        let test = selected.ok_or_else(|| eyre!("Select an exact test"))?;
        let mut runtime = provider
            .runtime(discovery, test)?
            .ok_or_else(|| eyre!("No verified isolated runtime"))?;
        runtime.check(discovery, test)?;
        runtime.registered_tests.sort_unstable();
        Ok(runtime)
    }

    /// # Errors
    /// Fail closed unless a fresh discovery verifies both the reviewed source and
    /// the runtime. A prior UI report is never permission to run.
    pub fn run(
        provider: &impl TestProvider,
        target: &ReviewedTestFile,
        test: &str,
    ) -> eyre::Result<TestReceipt> {
        let plan = Self::plan(provider, target, Some(test))?;
        let runtime = plan
            .runtime
            .as_ref()
            .ok_or_else(|| eyre!("Cannot run this test. {}", plan.next_step))?;
        let current = Self::checked_runtime(provider, &plan.discovery, Some(test))?;
        ensure!(
            runtime == &current,
            "Client identity or registration changed before dispatch. Recheck the plan"
        );
        let mut id = [0_u8; 16];
        getrandom::fill(&mut id).map_err(|e| eyre!("Cannot allocate test request ID: {e}"))?;
        let request = TestRequest {
            request_id: format!("{:032x}", u128::from_le_bytes(id)),
            revision: &target.revision,
            test_id: test,
            runtime,
        };
        let receipt = provider.dispatch(&request)?;
        receipt.check(&request)?;
        Ok(receipt)
    }
}
