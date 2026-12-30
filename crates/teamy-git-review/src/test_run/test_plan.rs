use super::GameTestKeepOpen;
use super::GameTestRunnerMode;
use super::TestDiscovery;
use super::TestInvocation;
use facet::Facet;

#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct TestPlan {
    pub discovery: TestDiscovery,
    pub filter: Option<String>,
    pub mode: GameTestRunnerMode,
    pub keep_open: Option<GameTestKeepOpen>,
    pub invocation: Option<TestInvocation>,
    pub next_step: String,
    pub can_run: bool,
}
