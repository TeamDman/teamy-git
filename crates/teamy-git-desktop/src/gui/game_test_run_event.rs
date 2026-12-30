use teamy_git_review::test_run::TestOutputLine;
use teamy_git_review::test_run::TestReceipt;

#[derive(Debug)]
pub(super) enum GameTestRunEvent {
    Output(TestOutputLine),
    Finished(Box<Result<TestReceipt, String>>),
}
