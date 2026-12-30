//! Evidence required from a trusted test provider, never from editable project
//! JSON, command arguments, a window title or an old log.
use super::ReviewedRevision;
use super::TestDiscovery;
use crate::domain::RepoRelativePath;
use eyre::ensure;
use facet::Facet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum TestWorld {
    DisposableSuperflat,
    Unverified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DispatchMode {
    /// The provider compares the complete target just before accepting one
    /// request, without launching a client, OS input, focus changes or audio.
    GuardedBackground,
    Unavailable,
}

/// Identity of one live client start, its isolated world and loaded source.
/// The provider must derive the source digest and registrations from the
/// running executable's manifest, not the working file or build directory.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct TestRuntime {
    pub instance_id: String,
    pub start_id: String,
    pub world_id: String,
    pub world: TestWorld,
    pub dispatch: DispatchMode,
    pub projection: String,
    pub project_root: String,
    pub toolchain_sha256: String,
    pub manifest_sha256: String,
    pub source_path: RepoRelativePath,
    pub source_sha256: String,
    /// Live registrations attributable to this exact source path.
    pub registered_tests: Vec<String>,
}

fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

impl TestRuntime {
    pub(super) fn check(&self, discovery: &TestDiscovery, test: &str) -> eyre::Result<()> {
        ensure!(
            !self.instance_id.trim().is_empty() && !self.start_id.trim().is_empty(),
            "Missing start-scoped client identity"
        );
        ensure!(
            !self.world_id.trim().is_empty() && self.world == TestWorld::DisposableSuperflat,
            "The client is not in a verified disposable superflat test world"
        );
        ensure!(
            self.dispatch == DispatchMode::GuardedBackground,
            "The provider cannot guard a background semantic run on this client"
        );
        ensure!(
            !self.projection.is_empty()
                && self.projection == discovery.projection
                && !self.project_root.is_empty()
                && self.project_root == discovery.project_root
                && digest(&self.toolchain_sha256)
                && self.toolchain_sha256 == discovery.toolchain_sha256,
            "The client projection or toolchain does not match the reviewed project"
        );
        ensure!(
            digest(&self.manifest_sha256)
                && self.source_path == discovery.revision.path
                && self.source_sha256 == discovery.reviewed_sha256,
            "The running executable does not attest this exact reviewed source"
        );
        ensure!(
            self.registered_tests
                .iter()
                .filter(|id| id.as_str() == test)
                .count()
                == 1,
            "The selected test lacks a unique live registration for this source"
        );
        Ok(())
    }
}

/// Constructed only after a fresh provider check. This is a comparison guard,
/// not a bearer token. The runner must reject any changed field atomically.
#[derive(Debug)]
#[non_exhaustive]
pub struct TestRequest<'a> {
    pub request_id: String,
    pub revision: &'a ReviewedRevision,
    pub test_id: &'a str,
    pub runtime: &'a TestRuntime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum TestOutcome {
    Passed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct TestReceipt {
    pub revision: ReviewedRevision,
    pub test_id: String,
    pub request_id: String,
    pub instance_id: String,
    pub start_id: String,
    pub world_id: String,
    pub manifest_sha256: String,
    pub status: TestOutcome,
    pub log: String,
}

impl TestReceipt {
    pub(super) fn check(&self, request: &TestRequest<'_>) -> eyre::Result<()> {
        let runtime = request.runtime;
        ensure!(
            &self.revision == request.revision
                && self.test_id == request.test_id
                && self.request_id == request.request_id
                && self.instance_id == runtime.instance_id
                && self.start_id == runtime.start_id
                && self.world_id == runtime.world_id
                && self.manifest_sha256 == runtime.manifest_sha256
                && !self.log.trim().is_empty(),
            "Unmatched test receipt. The outcome is unknown. Check the runner before retrying"
        );
        Ok(())
    }
}
