use super::GameTestKeepOpen;
use super::GameTestRunnerMode;
use super::ReviewedTestFile;
use super::TestOutputLine;
use super::TestPlan;
use super::TestProvider;
use super::TestReceipt;
use super::TestRunRequest;
use super::sha256;
use super::validate_filter;
use eyre::ensure;
use eyre::eyre;
use std::path::PathBuf;
use teamy_cancellation::CancellationScope;

#[derive(Debug)]
pub struct TestRun;

impl TestRun {
    /// Build an executable plan for a reviewed test file.
    ///
    /// # Errors
    /// Rejects provider/revision mismatches, invalid filter syntax, or incompatible mode options.
    pub fn plan(
        provider: &impl TestProvider,
        target: &ReviewedTestFile,
        filter: Option<&str>,
        mode: GameTestRunnerMode,
        keep_open: Option<GameTestKeepOpen>,
    ) -> eyre::Result<TestPlan> {
        ensure!(
            mode == GameTestRunnerMode::Client || keep_open.is_none(),
            "--keep-open is only supported with --mode client"
        );
        let discovery = provider.discover(target)?;
        ensure!(
            discovery.revision == target.revision,
            "Provider returned a different review revision"
        );
        ensure!(
            discovery.reviewed_sha256 == sha256(&target.bytes),
            "Provider source digest differs from the pinned review"
        );
        let resolved_filter = match filter {
            Some(raw) => Some(validate_filter(raw)?),
            None => discovery.default_filter(),
        };
        if let Some(reason) = &discovery.blocked_reason {
            return Ok(TestPlan {
                next_step: reason.clone(),
                discovery,
                filter: resolved_filter,
                mode,
                keep_open,
                invocation: None,
                can_run: false,
            });
        }
        let Some(selected_filter) = resolved_filter else {
            return Ok(TestPlan {
                discovery,
                filter: None,
                mode,
                keep_open,
                invocation: None,
                next_step:
                    "Specify a --filter selector (for example sfm:my_test or sfm:prefix_*) to run"
                        .to_owned(),
                can_run: false,
            });
        };
        let invocation =
            provider.invocation(&discovery, &selected_filter, mode, keep_open.as_ref())?;
        let next_step = format!("Ready: {}", invocation.display_command());
        Ok(TestPlan {
            discovery,
            filter: Some(selected_filter),
            mode,
            keep_open,
            invocation: Some(invocation),
            next_step,
            can_run: true,
        })
    }

    /// Plan and execute a `GameTest` run, streaming output lines incrementally.
    ///
    /// # Errors
    /// Fails if discovery fails, the runner CLI is unavailable, no filter is resolved,
    /// or the runner process cannot be launched.
    pub fn run(
        provider: &impl TestProvider,
        target: &ReviewedTestFile,
        filter: Option<&str>,
        mode: GameTestRunnerMode,
        keep_open: Option<GameTestKeepOpen>,
        cancel: &CancellationScope,
        on_output: &mut dyn FnMut(TestOutputLine),
    ) -> eyre::Result<TestReceipt> {
        let plan = Self::plan(provider, target, filter, mode, keep_open)?;
        let invocation = plan
            .invocation
            .ok_or_else(|| eyre!("Cannot run GameTests: {}", plan.next_step))?;
        let selected_filter = plan
            .filter
            .ok_or_else(|| eyre!("Cannot run GameTests: {}", plan.next_step))?;
        let request = TestRunRequest {
            revision: target.revision.clone(),
            projection: plan.discovery.projection,
            repo_root: PathBuf::from(&plan.discovery.repo_root),
            project_root: PathBuf::from(&plan.discovery.project_root),
            filter: selected_filter,
            mode: plan.mode,
            keep_open: plan.keep_open,
            working_tree_differs: plan.discovery.working_tree_differs,
            invocation,
        };
        provider.run(&request, cancel, on_output)
    }
}
