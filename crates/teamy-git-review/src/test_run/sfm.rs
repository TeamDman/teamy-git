use super::GameTestKeepOpen;
use super::GameTestRunnerMode;
use super::ReviewedTestFile;
use super::TestDiscovery;
use super::TestInvocation;
use super::TestOutputLine;
use super::TestProvider;
use super::TestReceipt;
use super::TestRunRequest;
use super::display_path;
use super::process_runner;
use super::sfm_catalog;
use super::sfm_projection::Projection;
use super::sha256;
use super::validate_filter;
use crate::domain::RepoRelativePath;
use eyre::ensure;
use eyre::eyre;
use std::path::Path;
use std::path::PathBuf;
use teamy_cancellation::CancellationScope;

pub const WORKING_TREE_DIFFERS_WARNING: &str =
    "Working tree differs from reviewed blob — running against current working tree";

const NO_HISTORICAL_GENERATOR_LOGS_WARNING: &str =
    "Dynamic generator has no historical log entries — specify a --filter selector to run";

/// Real SFM `GameTest` provider backed by the installed `sfm` CLI (`sfm game-test run-server` / `run-client`).
#[derive(Clone, Debug, Default)]
pub struct SfmProvider {
    /// Optional explicit `sfm` executable path (defaults to searching `PATH`).
    pub executable_override: Option<PathBuf>,
}

impl SfmProvider {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            executable_override: None,
        }
    }

    #[must_use]
    pub const fn with_executable(executable: PathBuf) -> Self {
        Self {
            executable_override: Some(executable),
        }
    }

    #[must_use]
    pub fn accepts(path: &RepoRelativePath) -> bool {
        let name = path.as_str();
        (name.starts_with("gametest/java/") || name.contains("/gametest/java/"))
            && Path::new(name)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("java"))
    }

    /// Build the exact `sfm game-test` command invocation for a projection, repo root, filter, and mode.
    ///
    /// # Errors
    /// Rejects empty or malformed filters, missing projection/repo-root values, or `--keep-open` in server mode.
    pub fn build_invocation(
        program: &Path,
        projection: &str,
        repo_root: &Path,
        filter: &str,
        mode: GameTestRunnerMode,
        keep_open: Option<&GameTestKeepOpen>,
    ) -> eyre::Result<TestInvocation> {
        let clean_projection = projection.trim();
        ensure!(!clean_projection.is_empty(), "Missing SFM projection key");
        let clean_repo_root = display_path(repo_root);
        ensure!(
            !clean_repo_root.trim().is_empty(),
            "Missing SFM repository root"
        );
        let clean_filter = validate_filter(filter)?;
        ensure!(
            mode == GameTestRunnerMode::Client || keep_open.is_none(),
            "--keep-open is only supported with --mode client"
        );
        let clean_program = display_path(program);
        ensure!(
            !clean_program.trim().is_empty(),
            "Missing SFM CLI executable"
        );
        let mut args = vec![
            "game-test".to_owned(),
            mode.subcommand().to_owned(),
            "--projection".to_owned(),
            clean_projection.to_owned(),
            "--repo-root".to_owned(),
            clean_repo_root.clone(),
            "--filter".to_owned(),
            clean_filter,
        ];
        if let Some(keep_open) = keep_open {
            args.push(keep_open.cli_arg()?);
        }
        Ok(TestInvocation {
            program: clean_program,
            args,
            working_dir: clean_repo_root,
        })
    }

    fn resolve_executable(&self, checkout_root: &Path) -> eyre::Result<PathBuf> {
        if let Some(override_path) = &self.executable_override {
            return Ok(super::strip_windows_verbatim_path(override_path));
        }
        sfm_catalog::sfm_executable(checkout_root)
    }

    pub(super) fn inspect(
        target: &ReviewedTestFile,
        resolve_sfm: impl FnOnce(&Path) -> eyre::Result<PathBuf>,
        catalog: impl FnOnce(&Path, &Path) -> eyre::Result<String>,
    ) -> eyre::Result<TestDiscovery> {
        ensure!(
            Self::accepts(&target.revision.path),
            "Expected a GameTest Java source file"
        );
        let project = Projection::inspect(target)?;
        let reviewed_sha256 = sha256(&target.bytes);
        let working_tree_differs = project.source != reviewed_sha256;
        let mut warnings = Vec::new();
        if working_tree_differs {
            warnings.push(WORKING_TREE_DIFFERS_WARNING.to_owned());
        }
        let repo_root = display_path(&project.repo_root);
        let project_root = display_path(&project.root);

        match resolve_sfm(&project.canonical_repo_root) {
            Err(missing) => Ok(TestDiscovery {
                provider: "sfm".to_owned(),
                revision: target.revision.clone(),
                projection: project.key,
                repo_root,
                project_root,
                toolchain_sha256: project.lock,
                reviewed_sha256,
                working_sha256: project.source,
                working_tree_differs,
                sfm_executable: None,
                catalog_entries: Vec::new(),
                tests: Vec::new(),
                logs: Vec::new(),
                warnings,
                blocked_reason: Some(missing.to_string()),
            }),
            Ok(program) => {
                let entries = catalog(&program, &project.root)?;
                let evidence = sfm_catalog::evidence(&project, &entries)?;
                if evidence.tests.is_empty() && !evidence.entries.is_empty() {
                    warnings.push(NO_HISTORICAL_GENERATOR_LOGS_WARNING.to_owned());
                }
                Ok(TestDiscovery {
                    provider: "sfm".to_owned(),
                    revision: target.revision.clone(),
                    projection: project.key,
                    repo_root,
                    project_root,
                    toolchain_sha256: project.lock,
                    reviewed_sha256,
                    working_sha256: project.source,
                    working_tree_differs,
                    sfm_executable: Some(display_path(&program)),
                    catalog_entries: evidence.entries,
                    tests: evidence.tests,
                    logs: evidence.logs,
                    warnings,
                    blocked_reason: None,
                })
            }
        }
    }
}

impl TestProvider for SfmProvider {
    fn discover(&self, target: &ReviewedTestFile) -> eyre::Result<TestDiscovery> {
        Self::inspect(
            target,
            |checkout| self.resolve_executable(checkout),
            sfm_catalog::catalog,
        )
    }

    fn invocation(
        &self,
        discovery: &TestDiscovery,
        filter: &str,
        mode: GameTestRunnerMode,
        keep_open: Option<&GameTestKeepOpen>,
    ) -> eyre::Result<TestInvocation> {
        let program = if let Some(override_path) = &self.executable_override {
            super::strip_windows_verbatim_path(override_path)
        } else if let Some(found) = &discovery.sfm_executable {
            PathBuf::from(found)
        } else {
            self.resolve_executable(Path::new(&discovery.repo_root))
                .map_err(|err| {
                    discovery
                        .blocked_reason
                        .as_deref()
                        .map_or(err, |reason| eyre!("{reason}"))
                })?
        };
        Self::build_invocation(
            &program,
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
        cancel: &CancellationScope,
        on_output: &mut dyn FnMut(TestOutputLine),
    ) -> eyre::Result<TestReceipt> {
        let outcome = process_runner::run_invocation(&request.invocation, cancel, on_output)?;
        Ok(TestReceipt {
            revision: request.revision.clone(),
            projection: request.projection.clone(),
            repo_root: display_path(&request.repo_root),
            filter: request.filter.clone(),
            mode: request.mode,
            keep_open: request.keep_open.clone(),
            working_tree_differs: request.working_tree_differs,
            invocation: request.invocation.clone(),
            status: outcome.status,
            exit_code: outcome.exit_code,
            duration_ms: outcome.duration_ms,
            output: outcome.output,
        })
    }
}
