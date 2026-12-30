use super::process_runner::run_invocation;
use super::sfm_projection::Projection;
use super::*;
use crate::domain::BlobId;
use crate::domain::GitObjectId;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use eyre::eyre;
use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;
use teamy_cancellation::CancellationScope;
use teamy_cancellation::CancellationToken;
use tempfile::TempDir;
use tempfile::tempdir;

fn make_target(folder: &Path) -> ReviewedTestFile {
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

fn setup_projection() -> (TempDir, PathBuf, ReviewedTestFile, PathBuf) {
    let temp = tempdir().unwrap();
    let platform = temp.path().join("platform/minecraft");
    let root = platform.join("projections/sfm-4.35.0/mc-26.1.2");
    let target = make_target(&root.join("src"));
    let file = target.folder.join(target.revision.path.as_str());
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, &target.bytes).unwrap();
    fs::write(
        platform.join("projections.json"),
        r#"{"schema_version":1,"projections":{"sfm-4.35.0/mc-26.1.2":{"minecraft_version":"26.1.2","mod_version":"4.35.0","environment":"release"}}}"#,
    )
    .unwrap();
    fs::write(
        root.join("gradle.properties"),
        "mod_version=4.35.0\nminecraft_version=26.1.2\n",
    )
    .unwrap();
    fs::write(root.join("sfm-toolchain.lock.json"), "{}").unwrap();
    (temp, root, target, file)
}

#[test]
fn strip_windows_verbatim_prefix_handles_drive_unc_and_plain_paths() {
    assert_eq!(
        strip_windows_verbatim_prefix(r"\\?\C:\Work\sfm-repo"),
        r"C:\Work\sfm-repo"
    );
    assert_eq!(
        strip_windows_verbatim_prefix(r"\\?\UNC\fileserver\share\sfm"),
        r"\\fileserver\share\sfm"
    );
    assert_eq!(
        strip_windows_verbatim_prefix(r"C:\Work\sfm-repo"),
        r"C:\Work\sfm-repo"
    );
    assert_eq!(
        strip_windows_verbatim_prefix("/tmp/sfm/repo"),
        "/tmp/sfm/repo"
    );
}

#[test]
fn projection_derives_repo_root_and_strips_verbatim_prefix() {
    let (temp, root, target, file) = setup_projection();
    let logs = root.join("runGameTest/logs");
    fs::create_dir_all(&logs).unwrap();
    fs::write(
        logs.join("latest.log"),
        "Invoking SFM game test generator: Sample\nGenerated SFM game test: first\nGenerated SFM game test: second\nInvoking SFM game test generator: Another\nGenerated SFM game test: unrelated\n",
    )
    .unwrap();

    let derived = Projection::derive_repo_root(&root).unwrap();
    assert_eq!(derived, strip_windows_verbatim_path(temp.path()));

    let catalog = format!(
        "dynamic:example.Sample dynamic  example.Sample  {}:1",
        file.display()
    );
    let discovery = SfmProvider::inspect(
        &target,
        |_| Ok(PathBuf::from(r"\\?\C:\Tools\bin\sfm.exe")),
        |_, _| Ok(catalog.clone()),
    )
    .unwrap();
    assert_eq!(discovery.projection, "sfm-4.35.0/mc-26.1.2");
    assert!(!discovery.repo_root.starts_with(r"\\?\"));
    assert!(!discovery.project_root.starts_with(r"\\?\"));
    assert_eq!(
        discovery.sfm_executable.as_deref(),
        Some(r"C:\Tools\bin\sfm.exe")
    );
    assert!(!discovery.working_tree_differs);
    assert_eq!(discovery.blocked_reason, None);
    assert_eq!(discovery.warnings, Vec::<String>::new());
    assert_eq!(
        discovery
            .tests
            .iter()
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>(),
        ["sfm:first", "sfm:second"]
    );
    assert_eq!(
        discovery.default_filter().as_deref(),
        Some("sfm:first,sfm:second")
    );

    assert!(
        SfmProvider::inspect(
            &target,
            |_| Ok(PathBuf::from("sfm.exe")),
            |_, _| Ok("sfm:unrelated  Another  elsewhere.java:1".into()),
        )
        .unwrap_err()
        .to_string()
        .contains("this exact file")
    );

    fs::write(
        root.join("gradle.properties"),
        "mod_version=4.35.0\nminecraft_version=1.19.2\n",
    )
    .unwrap();
    assert!(
        SfmProvider::inspect(
            &target,
            |_| Ok(PathBuf::from("sfm.exe")),
            |_, _| panic!("mismatched version should fail before catalog"),
        )
        .unwrap_err()
        .to_string()
        .contains("mismatched minecraft_version")
    );
}

#[test]
fn sfm_provider_builds_exact_server_and_client_invocations() {
    let program = Path::new(r"\\?\C:\Tools\bin\sfm.exe");
    let repo_root = Path::new(r"\\?\C:\Work\sfm-repo");
    let projection = "sfm-4.35.0/mc-26.1.2";
    let filter = "sfm:direct_cached_provider_appearance_removal_replacement";

    let server = SfmProvider::build_invocation(
        program,
        projection,
        repo_root,
        filter,
        GameTestRunnerMode::Server,
        None,
    )
    .unwrap();
    assert_eq!(server.program, r"C:\Tools\bin\sfm.exe");
    assert_eq!(server.working_dir, r"C:\Work\sfm-repo");
    assert_eq!(
        server.args,
        vec![
            "game-test",
            "run-server",
            "--projection",
            "sfm-4.35.0/mc-26.1.2",
            "--repo-root",
            r"C:\Work\sfm-repo",
            "--filter",
            filter,
        ]
    );

    let client = SfmProvider::build_invocation(
        program,
        projection,
        repo_root,
        "wither_aggro_*",
        GameTestRunnerMode::Client,
        None,
    )
    .unwrap();
    assert_eq!(client.args[1], "run-client");
    assert_eq!(client.args[7], "wither_aggro_*");
    assert_eq!(client.args.len(), 8);

    let client_keep_forever = SfmProvider::build_invocation(
        program,
        projection,
        repo_root,
        filter,
        GameTestRunnerMode::Client,
        Some(&GameTestKeepOpen::Forever),
    )
    .unwrap();
    assert_eq!(
        client_keep_forever.args.last().map(String::as_str),
        Some("--keep-open")
    );

    let client_keep_duration = SfmProvider::build_invocation(
        program,
        projection,
        repo_root,
        filter,
        GameTestRunnerMode::Client,
        Some(&GameTestKeepOpen::Duration("5m".to_owned())),
    )
    .unwrap();
    assert_eq!(
        client_keep_duration.args.last().map(String::as_str),
        Some("--keep-open=5m")
    );

    let server_keep_err = SfmProvider::build_invocation(
        program,
        projection,
        repo_root,
        filter,
        GameTestRunnerMode::Server,
        Some(&GameTestKeepOpen::Forever),
    )
    .unwrap_err();
    assert!(server_keep_err.to_string().contains("--keep-open"));

    for bad_filter in ["", "   ", "--bogus", "sfm:one\ntwo", ","] {
        assert!(
            validate_filter(bad_filter).is_err(),
            "expected filter {bad_filter:?} to fail"
        );
    }
    for good_filter in [
        "sfm:exact_name",
        "unqualified_name",
        "sfm:wither_*",
        "sfm:first,sfm:second",
        "*",
    ] {
        assert!(
            validate_filter(good_filter).is_ok(),
            "expected filter {good_filter:?} to pass"
        );
    }
}

struct StubProvider {
    discovery: TestDiscovery,
    outcome: TestOutcome,
    exit_code: Option<i32>,
    lines: Vec<TestOutputLine>,
    captured_requests: RefCell<Vec<TestRunRequest>>,
}

impl TestProvider for StubProvider {
    fn discover(&self, _target: &ReviewedTestFile) -> eyre::Result<TestDiscovery> {
        Ok(self.discovery.clone())
    }

    fn invocation(
        &self,
        discovery: &TestDiscovery,
        filter: &str,
        mode: GameTestRunnerMode,
        keep_open: Option<&GameTestKeepOpen>,
    ) -> eyre::Result<TestInvocation> {
        let program = discovery
            .sfm_executable
            .as_deref()
            .ok_or_else(|| eyre!("sfm missing"))?;
        SfmProvider::build_invocation(
            Path::new(program),
            &discovery.projection,
            Path::new(&discovery.repo_root),
            filter,
            mode,
            keep_open,
        )
    }

    fn run(
        &self,
        request: &TestRunRequest,
        _cancel: &CancellationScope,
        on_output: &mut dyn FnMut(TestOutputLine),
    ) -> eyre::Result<TestReceipt> {
        self.captured_requests.borrow_mut().push(request.clone());
        for line in &self.lines {
            on_output(line.clone());
        }
        Ok(TestReceipt {
            revision: request.revision.clone(),
            projection: request.projection.clone(),
            repo_root: display_path(&request.repo_root),
            filter: request.filter.clone(),
            mode: request.mode,
            keep_open: request.keep_open.clone(),
            working_tree_differs: request.working_tree_differs,
            invocation: request.invocation.clone(),
            status: self.outcome,
            exit_code: self.exit_code,
            duration_ms: 42,
            output: self.lines.clone(),
        })
    }
}

#[test]
fn working_tree_differs_warns_without_blocking_discovery_or_execution() {
    let (_temp, _root, target, file) = setup_projection();
    fs::write(
        &file,
        b"@SFMGameTestGenerator class Sample { /* edited */ }",
    )
    .unwrap();
    let static_catalog = format!("sfm:sample  example.Sample  {}:1", file.display());
    let discovery = SfmProvider::inspect(
        &target,
        |_| Ok(PathBuf::from(r"C:\Tools\bin\sfm.exe")),
        |_, _| Ok(static_catalog),
    )
    .unwrap();
    assert!(discovery.working_tree_differs);
    assert_ne!(discovery.working_sha256, discovery.reviewed_sha256);
    assert_eq!(discovery.blocked_reason, None);
    assert!(
        discovery
            .warnings
            .iter()
            .any(|warning| warning == WORKING_TREE_DIFFERS_WARNING)
    );
    assert_eq!(discovery.tests.len(), 1);
    assert_eq!(discovery.tests[0].id, "sfm:sample");

    let provider = StubProvider {
        discovery,
        outcome: TestOutcome::Passed,
        exit_code: Some(0),
        lines: vec![TestOutputLine {
            stream: TestOutputStream::Stdout,
            text: "PASSED sfm:sample".to_owned(),
        }],
        captured_requests: RefCell::new(Vec::new()),
    };
    let plan = TestRun::plan(&provider, &target, None, GameTestRunnerMode::Server, None).unwrap();
    assert!(plan.can_run);
    assert_eq!(plan.filter.as_deref(), Some("sfm:sample"));

    let mut streamed = Vec::new();
    let receipt = CancellationToken::new()
        .with_scope(|scope| {
            TestRun::run(
                &provider,
                &target,
                None,
                GameTestRunnerMode::Server,
                None,
                &scope,
                &mut |line| streamed.push(line),
            )
        })
        .unwrap();
    assert!(receipt.working_tree_differs);
    assert_eq!(receipt.status, TestOutcome::Passed);
    assert_eq!(streamed.len(), 1);
}

#[test]
fn dynamic_generator_without_historical_logs_allows_explicit_filter() {
    let (_temp, _root, target, file) = setup_projection();
    let catalog = format!(
        "dynamic:example.Sample dynamic  example.Sample  {}:1",
        file.display()
    );
    let discovery = SfmProvider::inspect(
        &target,
        |_| Ok(PathBuf::from(r"C:\Tools\bin\sfm.exe")),
        |_, _| Ok(catalog),
    )
    .unwrap();
    assert_eq!(discovery.tests, Vec::<TestCase>::new());
    assert_eq!(discovery.blocked_reason, None);
    assert!(discovery.warnings.iter().any(|w| w.contains("--filter")));

    let provider = StubProvider {
        discovery,
        outcome: TestOutcome::Passed,
        exit_code: Some(0),
        lines: Vec::new(),
        captured_requests: RefCell::new(Vec::new()),
    };
    let without_filter =
        TestRun::plan(&provider, &target, None, GameTestRunnerMode::Server, None).unwrap();
    assert!(!without_filter.can_run);
    assert!(without_filter.next_step.contains("--filter"));

    let with_filter = TestRun::plan(
        &provider,
        &target,
        Some("sfm:direct_cached_*"),
        GameTestRunnerMode::Server,
        None,
    )
    .unwrap();
    assert!(with_filter.can_run);
    assert_eq!(with_filter.filter.as_deref(), Some("sfm:direct_cached_*"));
    assert_eq!(
        with_filter.invocation.as_ref().unwrap().args[7],
        "sfm:direct_cached_*"
    );
}

#[test]
fn missing_sfm_cli_reports_blocked_cleanly() {
    let (_temp, _root, target, _file) = setup_projection();
    let discovery = SfmProvider::inspect(
        &target,
        |_| Err(eyre!("Install the SFM CLI (sfm.exe) on PATH")),
        |_, _| panic!("catalog should not be invoked when sfm is missing"),
    )
    .unwrap();
    assert_eq!(discovery.sfm_executable, None);
    assert!(
        discovery
            .blocked_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("sfm.exe"))
    );
    let provider = StubProvider {
        discovery,
        outcome: TestOutcome::Failed,
        exit_code: None,
        lines: Vec::new(),
        captured_requests: RefCell::new(Vec::new()),
    };
    let plan = TestRun::plan(
        &provider,
        &target,
        Some("sfm:example"),
        GameTestRunnerMode::Server,
        None,
    )
    .unwrap();
    assert!(!plan.can_run);
    assert!(plan.invocation.is_none());
    assert!(plan.next_step.contains("sfm.exe"));
}

#[cfg(windows)]
fn shell_invocation(dir: &Path, script: &str) -> TestInvocation {
    TestInvocation {
        program: "cmd.exe".to_owned(),
        args: vec!["/C".to_owned(), script.to_owned()],
        working_dir: display_path(dir),
    }
}

#[cfg(not(windows))]
fn shell_invocation(dir: &Path, script: &str) -> TestInvocation {
    TestInvocation {
        program: "sh".to_owned(),
        args: vec!["-c".to_owned(), script.to_owned()],
        working_dir: display_path(dir),
    }
}

#[test]
fn streaming_process_runner_captures_stdout_stderr_and_exit_codes() {
    let temp = tempdir().unwrap();
    let pass_script = if cfg!(windows) {
        "echo hello-stdout & echo hello-stderr 1>&2 & exit /b 0"
    } else {
        "echo hello-stdout; echo hello-stderr >&2; exit 0"
    };
    let mut streamed = Vec::new();
    let pass = CancellationToken::new()
        .with_scope(|scope| {
            run_invocation(
                &shell_invocation(temp.path(), pass_script),
                &scope,
                &mut |line| {
                    streamed.push(line);
                },
            )
        })
        .unwrap();
    assert_eq!(pass.status, TestOutcome::Passed);
    assert_eq!(pass.exit_code, Some(0));
    assert_eq!(streamed, pass.output);
    assert!(
        pass.output
            .iter()
            .any(|l| { l.stream == TestOutputStream::Stdout && l.text.trim() == "hello-stdout" })
    );
    assert!(
        pass.output
            .iter()
            .any(|l| { l.stream == TestOutputStream::Stderr && l.text.trim() == "hello-stderr" })
    );

    let fail_script = if cfg!(windows) {
        "echo failing-test & exit /b 3"
    } else {
        "echo failing-test; exit 3"
    };
    let fail = CancellationToken::new()
        .with_scope(|scope| {
            run_invocation(
                &shell_invocation(temp.path(), fail_script),
                &scope,
                &mut |_| {},
            )
        })
        .unwrap();
    assert_eq!(fail.status, TestOutcome::Failed);
    assert_eq!(fail.exit_code, Some(3));
    assert!(fail.output.iter().any(|l| l.text.trim() == "failing-test"));
}

#[test]
fn cooperative_cancellation_kills_running_child_process() {
    let temp = tempdir().unwrap();
    let script = if cfg!(windows) {
        "echo started-child & ping -n 30 127.0.0.1 >nul"
    } else {
        "echo started-child; sleep 30"
    };
    let token = CancellationToken::new();
    let cancel_trigger = token.clone();
    let started = Instant::now();
    let outcome = token
        .with_scope(|scope| {
            run_invocation(
                &shell_invocation(temp.path(), script),
                &scope,
                &mut |line| {
                    if line.text.contains("started-child") {
                        cancel_trigger.request_cancel("unit test cancellation");
                    }
                },
            )
        })
        .unwrap();
    let elapsed = started.elapsed();
    assert_eq!(outcome.status, TestOutcome::Cancelled);
    assert_eq!(outcome.exit_code, None);
    assert!(
        outcome
            .output
            .iter()
            .any(|line| line.text.contains("started-child")),
        "expected streamed output before cancellation: {:?}",
        outcome.output
    );
    assert!(
        elapsed.as_secs() < 10,
        "child process cancellation took too long: {elapsed:?}"
    );
}
