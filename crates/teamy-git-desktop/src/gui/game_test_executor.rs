use std::fmt;
use teamy_cancellation::CancellationScope;
use teamy_git_review::store::SessionStore;
use teamy_git_review::test_run::GameTestKeepOpen;
use teamy_git_review::test_run::GameTestRunnerMode;
use teamy_git_review::test_run::ReviewedRevision;
use teamy_git_review::test_run::TestDiscovery;
use teamy_git_review::test_run::TestOutputLine;
use teamy_git_review::test_run::TestPlan;
use teamy_git_review::test_run::TestReceipt;

/// Backend interface used by the desktop `GameTests` modal to plan and run tests.
pub(super) trait GameTestExecutor: Send + Sync + fmt::Debug {
    fn plan(&self, store: &SessionStore, revision: &ReviewedRevision) -> eyre::Result<TestPlan>;

    fn run(
        &self,
        discovery: &TestDiscovery,
        filter: &str,
        mode: GameTestRunnerMode,
        keep_open: Option<GameTestKeepOpen>,
        cancel: &CancellationScope,
        on_output: &mut dyn FnMut(TestOutputLine),
    ) -> eyre::Result<TestReceipt>;
}
