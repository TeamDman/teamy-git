//! SFM `GameTest` discovery, planning, and streaming execution via `sfm game-test`.
mod game_test_keep_open;
mod game_test_runner_mode;
mod process_runner;
mod reviewed_revision;
mod reviewed_test_file;
mod sfm;
mod sfm_catalog;
mod sfm_projection;
mod test_case;
mod test_discovery;
mod test_invocation;
mod test_outcome;
mod test_output_line;
mod test_output_stream;
mod test_plan;
mod test_provider;
mod test_receipt;
mod test_run;
mod test_run_request;
#[cfg(test)]
mod tests;

use eyre::ensure;
pub use game_test_keep_open::GameTestKeepOpen;
pub use game_test_runner_mode::GameTestRunnerMode;
pub use reviewed_revision::ReviewedRevision;
pub use reviewed_test_file::ReviewedTestFile;
pub use sfm::SfmProvider;
pub use sfm::WORKING_TREE_DIFFERS_WARNING;
pub use sfm_catalog::sfm_executable;
pub use sfm_projection::display_path;
pub use sfm_projection::strip_windows_verbatim_path;
pub use sfm_projection::strip_windows_verbatim_prefix;
use sha2::Digest;
use sha2::Sha256;
pub use test_case::TestCase;
pub use test_discovery::TestDiscovery;
pub use test_invocation::TestInvocation;
pub use test_outcome::TestOutcome;
pub use test_output_line::TestOutputLine;
pub use test_output_stream::TestOutputStream;
pub use test_plan::TestPlan;
pub use test_provider::TestProvider;
pub use test_receipt::TestReceipt;
pub use test_run::TestRun;
pub use test_run_request::TestRunRequest;

pub(super) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Validate a `sfm game-test --filter` selector.
///
/// SFM accepts qualified names (`sfm:name`), unqualified names (`name`),
/// wildcards (`*`, `?`), and comma-separated selector lists.
///
/// # Errors
/// Rejects empty selectors, leading hyphens, or control characters.
pub fn validate_filter(raw: &str) -> eyre::Result<String> {
    let trimmed = raw.trim();
    ensure!(!trimmed.is_empty(), "Test filter must not be empty");
    ensure!(
        !trimmed.starts_with('-'),
        "Test filter must not start with '-'"
    );
    ensure!(
        !trimmed.chars().any(char::is_control),
        "Test filter must not contain control characters"
    );
    ensure!(
        trimmed.split(',').any(|part| !part.trim().is_empty()),
        "Test filter must contain at least one selector"
    );
    Ok(trimmed.to_owned())
}
