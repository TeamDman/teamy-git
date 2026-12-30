use super::GameTestKeepOpen;
use super::GameTestRunnerMode;
use super::ReviewedRevision;
use super::TestInvocation;
use super::TestOutcome;
use super::TestOutputLine;
use facet::Facet;

/// Structured execution receipt emitted after a `GameTest` run finishes or is cancelled.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct TestReceipt {
    pub revision: ReviewedRevision,
    pub projection: String,
    pub repo_root: String,
    pub filter: String,
    pub mode: GameTestRunnerMode,
    pub keep_open: Option<GameTestKeepOpen>,
    pub working_tree_differs: bool,
    pub invocation: TestInvocation,
    pub status: TestOutcome,
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
    pub output: Vec<TestOutputLine>,
}

impl TestReceipt {
    /// Return true when the test runner exited cleanly with a passing status.
    #[must_use]
    pub const fn passed(&self) -> bool {
        matches!(self.status, TestOutcome::Passed)
    }

    /// Join captured output lines for copying or plain-text display.
    #[must_use]
    pub fn output_text(&self) -> String {
        self.output
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}
