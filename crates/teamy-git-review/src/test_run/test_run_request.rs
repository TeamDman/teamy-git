use super::GameTestKeepOpen;
use super::GameTestRunnerMode;
use super::ReviewedRevision;
use super::TestInvocation;
use std::path::PathBuf;

/// Fully resolved request passed to a [`super::TestProvider`] for execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestRunRequest {
    pub revision: ReviewedRevision,
    pub projection: String,
    pub repo_root: PathBuf,
    pub project_root: PathBuf,
    pub filter: String,
    pub mode: GameTestRunnerMode,
    pub keep_open: Option<GameTestKeepOpen>,
    pub working_tree_differs: bool,
    pub invocation: TestInvocation,
}
