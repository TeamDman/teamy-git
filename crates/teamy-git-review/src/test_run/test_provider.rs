use super::GameTestKeepOpen;
use super::GameTestRunnerMode;
use super::ReviewedTestFile;
use super::TestDiscovery;
use super::TestInvocation;
use super::TestOutputLine;
use super::TestReceipt;
use super::TestRunRequest;
use teamy_cancellation::CancellationScope;

pub trait TestProvider {
    /// Inspect the reviewed file and its backing project/catalog.
    ///
    /// # Errors
    /// Rejects invalid source locations, unreadable project metadata, or catalog failures.
    fn discover(&self, target: &ReviewedTestFile) -> eyre::Result<TestDiscovery>;

    /// Build the concrete runner command for a validated filter, mode, and keep-open policy.
    ///
    /// # Errors
    /// Rejects missing CLI binaries, invalid filters, or unsupported option combinations.
    fn invocation(
        &self,
        discovery: &TestDiscovery,
        filter: &str,
        mode: GameTestRunnerMode,
        keep_open: Option<&GameTestKeepOpen>,
    ) -> eyre::Result<TestInvocation>;

    /// Execute the test request, streaming stdout/stderr lines incrementally and respecting cancellation.
    ///
    /// # Errors
    /// Returns an error if the process cannot be spawned or monitored.
    fn run(
        &self,
        request: &TestRunRequest,
        cancel: &CancellationScope,
        on_output: &mut dyn FnMut(TestOutputLine),
    ) -> eyre::Result<TestReceipt>;
}
