use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;
use teamy_git_review::test_run::GameTestKeepOpen;
use teamy_git_review::test_run::GameTestRunnerMode;
use teamy_git_review::test_run::ReviewedTestFile;
use teamy_git_review::test_run::SfmProvider;
use teamy_git_review::test_run::TestRun;

/// Run SFM `GameTests` via `sfm game-test` (headless server by default).
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct GametestRunArgs {
    /// Review session ID.
    #[facet(args::named)]
    pub session: String,
    /// Reviewed `GameTest` Java file relative to the comparison root.
    #[facet(args::named)]
    pub path: String,
    /// Test filter selector (qualified ID, unqualified name, `*`/`?` glob, or comma-separated list).
    /// Omit to run the discovered candidate(s) for this file.
    #[facet(args::named, args::alias = "test")]
    pub filter: Option<String>,
    /// Runner mode: `server` (headless dedicated server, default) or `client` (integrated Minecraft client).
    #[facet(args::named)]
    pub mode: Option<GameTestRunnerMode>,
    /// Keep the integrated client open after tests pass (only valid with `--mode client`).
    /// Pass `--keep-open` to stay open indefinitely or `--keep-open=30s` / `--keep-open=5m` for a duration.
    #[facet(args::named, default)]
    pub keep_open: Option<Option<String>>,
}

impl GametestRunArgs {
    /// # Errors
    /// Returns validation, launch, or failed-test errors after emitting the execution receipt.
    pub fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let target = ReviewedTestFile::load(
            &store,
            &SessionId::parse(self.session)?,
            &RepoRelativePath::parse(self.path)?,
            None,
        )?;
        let keep_open = GameTestKeepOpen::from_cli_flag(self.keep_open)?;
        let receipt = TestRun::run(
            &SfmProvider::default(),
            &target,
            self.filter.as_deref(),
            self.mode.unwrap_or_default(),
            keep_open,
            cancel,
            &mut |line| {
                tracing::info!(
                    target: "teamy_git::gametest",
                    stream = ?line.stream,
                    "{}",
                    line.text
                );
            },
        )?;
        Ok(CliOutput::gametest_receipt(receipt))
    }
}
