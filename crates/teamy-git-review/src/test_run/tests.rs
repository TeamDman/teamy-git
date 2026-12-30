use super::*;
use std::cell::Cell;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn target(folder: &Path) -> ReviewedTestFile {
    ReviewedTestFile {
        revision: ReviewedRevision {
            session: SessionId::parse("fixture").unwrap(),
            head: GitObjectId::parse("a".repeat(40)).unwrap(),
            blob: BlobId::parse("b".repeat(40)).unwrap(),
            path: RepoRelativePath::parse("gametest/java/example/Sample.java").unwrap(),
        },
        folder: folder.to_path_buf(),
        bytes: b"@SFMGameTestGenerator class Sample {}".to_vec(),
    }
}

#[test]
fn static_catalog_and_generator_receipts_are_not_runtime_proof() {
    let temp = tempdir().unwrap();
    let platform = temp.path().join("platform/minecraft");
    let root = platform.join("projections/sfm-4.35.0/mc-26.1.2");
    let target = target(&root.join("src"));
    let file = target.folder.join(target.revision.path.as_str());
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, &target.bytes).unwrap();
    fs::write(platform.join("projections.json"),
        r#"{"schema_version":1,"projections":{"sfm-4.35.0/mc-26.1.2":{"minecraft_version":"26.1.2","mod_version":"4.35.0","environment":"release"}}}"#).unwrap();
    fs::write(
        root.join("gradle.properties"),
        "mod_version=4.35.0\nminecraft_version=26.1.2\n",
    )
    .unwrap();
    fs::write(root.join("sfm-toolchain.lock.json"), "{}").unwrap();
    let logs = root.join("runGameTest/logs");
    fs::create_dir_all(&logs).unwrap();
    fs::write(logs.join("latest.log"),"Invoking SFM game test generator: Sample\nGenerated SFM game test: first\nGenerated SFM game test: second\nInvoking SFM game test generator: Another\nGenerated SFM game test: unrelated\n").unwrap();
    let catalog = format!(
        "dynamic:example.Sample dynamic  example.Sample  {}:1",
        file.display()
    );
    let d = SfmProvider::inspect(&target, |_| Ok(catalog.clone())).unwrap();
    assert_eq!(d.projection, "sfm-4.35.0/mc-26.1.2");
    assert_eq!(d.reviewed_sha256, d.working_sha256);
    assert!(!d.runtime_verified);
    assert_eq!(
        d.tests.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        ["sfm:first", "sfm:second"]
    );
    assert!(
        d.tests
            .iter()
            .all(|test| test.evidence.contains("Historical"))
    );
    assert!(
        SfmProvider::inspect(&target, |_| {
            Ok("sfm:unrelated  Another  elsewhere.java:1".into())
        })
        .unwrap_err()
        .to_string()
        .contains("this exact file")
    );
    let static_catalog = format!("sfm:sample  example.Sample  {}:1", file.display());
    let d = SfmProvider::inspect(&target, |_| Ok(static_catalog)).unwrap();
    assert_eq!(d.tests[0].id, "sfm:sample");
    fs::write(&file, b"changed").unwrap();
    let stale =
        SfmProvider::inspect(&target, |_| panic!("must not query catalog for stale file")).unwrap();
    assert_eq!(stale.tests, []);
    assert_ne!(stale.working_sha256, stale.reviewed_sha256);
    fs::write(&file, &target.bytes).unwrap();
    assert!(
        SfmProvider::inspect(&target, |_| {
            fs::write(&file, b"edited during query")?;
            Ok(catalog)
        })
        .unwrap_err()
        .to_string()
        .contains("changed during discovery")
    );
    fs::write(
        root.join("gradle.properties"),
        "mod_version=4.35.0\nminecraft_version=1.19.2\n",
    )
    .unwrap();
    assert!(
        SfmProvider::inspect(&target, |_| panic!("mismatched version"))
            .unwrap_err()
            .to_string()
            .contains("mismatched minecraft_version")
    );
}

struct Mock {
    runtime: Option<TestRuntime>,
    reads: Cell<usize>,
    calls: Cell<usize>,
    restart: bool,
    receipt: fn(&mut TestReceipt),
}

impl Mock {
    fn fixture(target: &ReviewedTestFile) -> Self {
        Self {
            runtime: Some(TestRuntime {
                instance_id: "isolated-fixture".into(),
                start_id: "boot-1".into(),
                world_id: "disposable-1".into(),
                world: TestWorld::DisposableSuperflat,
                dispatch: DispatchMode::GuardedBackground,
                projection: "fixture".into(),
                project_root: "fixture-root".into(),
                toolchain_sha256: sha256(b"toolchain"),
                manifest_sha256: sha256(b"executable-manifest"),
                source_path: target.revision.path.clone(),
                source_sha256: sha256(&target.bytes),
                registered_tests: vec!["example:one".into(), "example:two".into()],
            }),
            reads: Cell::new(0),
            calls: Cell::new(0),
            restart: false,
            receipt: |_| {},
        }
    }
}

impl TestProvider for Mock {
    fn discover(&self, target: &ReviewedTestFile) -> eyre::Result<TestDiscovery> {
        Ok(TestDiscovery {
            revision: target.revision.clone(),
            provider: "fixture".into(),
            projection: "fixture".into(),
            project_root: "fixture-root".into(),
            toolchain_sha256: sha256(b"toolchain"),
            reviewed_sha256: sha256(&target.bytes),
            working_sha256: sha256(&target.bytes),
            catalog_entries: vec![],
            logs: vec![],
            // Deliberately claim success even when the actual runtime is absent.
            runtime_verified: true,
            blocked_reason: None,
            tests: ["example:one", "example:two"]
                .map(|id| TestCase {
                    id: id.into(),
                    evidence: "fixture".into(),
                })
                .into(),
        })
    }

    fn runtime(&self, _: &TestDiscovery, _: &str) -> eyre::Result<Option<TestRuntime>> {
        self.reads.set(self.reads.get() + 1);
        let mut runtime = self.runtime.clone();
        if self.restart
            && self.reads.get() > 1
            && let Some(value) = &mut runtime
        {
            value.start_id = "boot-2".into();
        }
        Ok(runtime)
    }

    fn dispatch(&self, request: &TestRequest<'_>) -> eyre::Result<TestReceipt> {
        self.calls.set(self.calls.get() + 1);
        let mut receipt = TestReceipt {
            revision: request.revision.clone(),
            test_id: request.test_id.into(),
            request_id: request.request_id.clone(),
            instance_id: request.runtime.instance_id.clone(),
            start_id: request.runtime.start_id.clone(),
            world_id: request.runtime.world_id.clone(),
            manifest_sha256: request.runtime.manifest_sha256.clone(),
            status: TestOutcome::Passed,
            log: "fixture.log".into(),
        };
        (self.receipt)(&mut receipt);
        Ok(receipt)
    }
}

#[test]
fn run_requires_exact_selection_and_runtime_proof() {
    let target = target(Path::new("fixture"));
    let mut provider = Mock::fixture(&target);
    let runtime = provider.runtime.take();
    assert!(
        TestRun::run(&provider, &target, "example:one")
            .unwrap_err()
            .to_string()
            .contains("No verified isolated runtime")
    );
    let blocked = TestRun::plan(&provider, &target, Some("example:one")).unwrap();
    assert!(!blocked.can_run);
    assert!(!blocked.discovery.runtime_verified);
    provider.runtime = runtime;
    assert!(!TestRun::plan(&provider, &target, None).unwrap().can_run);
    assert!(
        TestRun::run(&provider, &target, "example:*")
            .unwrap_err()
            .to_string()
            .contains("exact, unique candidate")
    );
    assert_eq!(provider.calls.get(), 0);
    let receipt = TestRun::run(&provider, &target, "example:two").unwrap();
    assert_eq!(provider.calls.get(), 1);
    assert_eq!(receipt.test_id, "example:two");
    assert_eq!(receipt.revision, target.revision);
    assert_eq!(receipt.status, TestOutcome::Passed);
    assert_ne!(
        receipt.request_id,
        TestRun::run(&provider, &target, "example:two")
            .unwrap()
            .request_id
    );
}

#[test]
fn incompatible_executable_world_or_registration_never_reaches_dispatch() {
    let target = target(Path::new("fixture"));
    let changes: &[fn(&mut TestRuntime)] = &[
        |r| r.instance_id.clear(),
        |r| r.start_id.clear(),
        |r| r.world_id.clear(),
        |r| r.world = TestWorld::Unverified,
        |r| r.dispatch = DispatchMode::Unavailable,
        |r| r.projection = "another release".into(),
        |r| r.project_root = "another worktree".into(),
        |r| r.toolchain_sha256 = sha256(b"other toolchain"),
        |r| r.manifest_sha256.clear(),
        |r| r.source_path = RepoRelativePath::parse("elsewhere/Sample.java").unwrap(),
        |r| r.source_sha256 = sha256(b"stale executable"),
        |r| r.registered_tests.clear(),
        |r| r.registered_tests.push("example:two".into()),
    ];
    for change in changes {
        let mut provider = Mock::fixture(&target);
        change(provider.runtime.as_mut().unwrap());
        let plan = TestRun::plan(&provider, &target, Some("example:two")).unwrap();
        assert!(!plan.can_run && !plan.discovery.runtime_verified && plan.runtime.is_none());
        let error = TestRun::run(&provider, &target, "example:two").unwrap_err();
        assert!(error.to_string().contains("Cannot run this test"));
        assert_eq!(provider.calls.get(), 0);
    }
    let mut provider = Mock::fixture(&target);
    provider.restart = true;
    let err = TestRun::run(&provider, &target, "example:two").unwrap_err();
    assert!(err.to_string().contains("changed before dispatch"));
    assert_eq!(provider.calls.get(), 0);
}

#[test]
fn unmatched_receipts_are_unknown_and_never_retried() {
    let target = target(Path::new("fixture"));
    let changes: &[fn(&mut TestReceipt)] = &[
        |r| r.revision.head = GitObjectId::parse("c".repeat(40)).unwrap(),
        |r| r.test_id = "example:one".into(),
        |r| r.request_id = "other".into(),
        |r| r.instance_id = "another".into(),
        |r| r.start_id = "boot-2".into(),
        |r| r.world_id = "another".into(),
        |r| r.manifest_sha256 = sha256(b"another-manifest"),
        |r| r.log.clear(),
    ];
    for &change in changes {
        let mut provider = Mock::fixture(&target);
        provider.receipt = change;
        let error = TestRun::run(&provider, &target, "example:two").unwrap_err();
        assert!(error.to_string().contains("outcome is unknown"));
        assert_eq!(provider.calls.get(), 1);
    }
    let mut provider = Mock::fixture(&target);
    provider.receipt = |r| r.status = TestOutcome::Failed;
    assert_eq!(
        TestRun::run(&provider, &target, "example:one")
            .unwrap()
            .status,
        TestOutcome::Failed
    );
}
