use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_review::test_run::ReviewedTestFile;
use teamy_git_review::test_run::SfmProvider;
use teamy_git_review::test_run::TestRun;

/// Check the reviewed source, projection, test evidence and run availability.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct GametestPlanArgs {
    /// Review session ID.
    #[facet(args::named)]
    pub session: String,
    /// Reviewed `GameTest` Java file relative to the comparison root.
    #[facet(args::named)]
    pub path: String,
    /// Exact qualified ID from gametest discover (no patterns).
    #[facet(args::named)]
    pub test: Option<String>,
}

impl GametestPlanArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let target = ReviewedTestFile::load(
            &store,
            &SessionId::parse(self.session)?,
            &RepoRelativePath::parse(self.path)?,
            None,
        )?;
        Ok(
            CliOutput::facet(TestRun::plan(&SfmProvider, &target, self.test.as_deref())?)
                .prefer_json(),
        )
    }
}
