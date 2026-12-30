use super::ReviewedTestFile;
use super::TestDiscovery;
use super::TestProvider;
use super::TestReceipt;
use super::TestRequest;
use super::sfm_catalog;
use super::sfm_projection::Projection;
use super::sha256;
use crate::domain::RepoRelativePath;
use eyre::bail;
use eyre::ensure;
use std::path::Path;

const NO_DISPATCH: &str = "No verified SFM client. Instance discovery cannot attest the loaded source, disposable world or live test registration. Native run-client starts a new client without a no-focus guarantee. The managed session targets sfm-dev/mc-1.19.2.";

#[derive(Clone, Copy, Debug)]
pub struct SfmProvider;

impl SfmProvider {
    #[must_use]
    pub fn accepts(path: &RepoRelativePath) -> bool {
        let name = path.as_str();
        (name.starts_with("gametest/java/") || name.contains("/gametest/java/"))
            && Path::new(name)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("java"))
    }

    pub(super) fn inspect(
        target: &ReviewedTestFile,
        catalog: impl FnOnce(&Path) -> eyre::Result<String>,
    ) -> eyre::Result<TestDiscovery> {
        ensure!(
            Self::accepts(&target.revision.path),
            "Expected a GameTest Java source file"
        );
        let project = Projection::inspect(target)?;
        let reviewed_sha256 = sha256(&target.bytes);
        let stale = project.source != reviewed_sha256;
        let (evidence, reason) = if stale {
            (
                sfm_catalog::Evidence::default(),
                "Working source differs from the reviewed blob",
            )
        } else {
            let entries = catalog(&project.root)?;
            let evidence = sfm_catalog::evidence(&project, &entries)?;
            ensure!(
                Projection::inspect(target)? == project,
                "The SFM projection changed during discovery. Retry with the current review"
            );
            let reason = if evidence.tests.is_empty() {
                "Dynamic generator found. No matching registration log. A live, versioned test catalog is required."
            } else {
                NO_DISPATCH
            };
            (evidence, reason)
        };
        Ok(TestDiscovery {
            provider: "sfm".into(),
            revision: target.revision.clone(),
            projection: project.key,
            project_root: project.root.display().to_string(),
            toolchain_sha256: project.lock,
            reviewed_sha256,
            working_sha256: project.source,
            catalog_entries: evidence.entries,
            tests: evidence.tests,
            logs: evidence.logs,
            runtime_verified: false,
            blocked_reason: Some(reason.into()),
        })
    }
}

impl TestProvider for SfmProvider {
    fn discover(&self, target: &ReviewedTestFile) -> eyre::Result<TestDiscovery> {
        Self::inspect(target, sfm_catalog::catalog)
    }

    fn dispatch(&self, _: &TestRequest<'_>) -> eyre::Result<TestReceipt> {
        bail!("{NO_DISPATCH}");
    }
}
