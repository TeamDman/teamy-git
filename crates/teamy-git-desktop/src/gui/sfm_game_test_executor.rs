use super::game_test_executor::GameTestExecutor;
use std::path::PathBuf;
use teamy_cancellation::CancellationScope;
use teamy_git_review::store::SessionStore;
use teamy_git_review::test_run::GameTestKeepOpen;
use teamy_git_review::test_run::GameTestRunnerMode;
use teamy_git_review::test_run::ReviewedRevision;
use teamy_git_review::test_run::ReviewedTestFile;
use teamy_git_review::test_run::SfmProvider;
use teamy_git_review::test_run::TestDiscovery;
use teamy_git_review::test_run::TestOutputLine;
use teamy_git_review::test_run::TestPlan;
use teamy_git_review::test_run::TestProvider;
use teamy_git_review::test_run::TestReceipt;
use teamy_git_review::test_run::TestRun;
use teamy_git_review::test_run::TestRunRequest;
use teamy_git_review::test_run::validate_filter;

/// Production desktop executor backed by the installed `sfm` CLI.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SfmGameTestExecutor;

impl GameTestExecutor for SfmGameTestExecutor {
    fn plan(&self, store: &SessionStore, revision: &ReviewedRevision) -> eyre::Result<TestPlan> {
        let file =
            ReviewedTestFile::load(store, &revision.session, &revision.path, Some(revision))?;
        TestRun::plan(
            &SfmProvider::default(),
            &file,
            None,
            GameTestRunnerMode::Server,
            None,
        )
    }

    fn run(
        &self,
        discovery: &TestDiscovery,
        filter: &str,
        mode: GameTestRunnerMode,
        keep_open: Option<GameTestKeepOpen>,
        cancel: &CancellationScope,
        on_output: &mut dyn FnMut(TestOutputLine),
    ) -> eyre::Result<TestReceipt> {
        let provider = SfmProvider::default();
        let clean_filter = validate_filter(filter)?;
        let invocation = provider.invocation(discovery, &clean_filter, mode, keep_open.as_ref())?;
        let request = TestRunRequest {
            revision: discovery.revision.clone(),
            projection: discovery.projection.clone(),
            repo_root: PathBuf::from(&discovery.repo_root),
            project_root: PathBuf::from(&discovery.project_root),
            filter: clean_filter,
            mode,
            keep_open,
            working_tree_differs: discovery.working_tree_differs,
            invocation,
        };
        provider.run(&request, cancel, on_output)
    }
}
