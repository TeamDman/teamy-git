use crate::cli::output::CliOutput;
use crate::domain::MethodCoverage;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::SessionMethodsOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Compare changes to exact JVM methods across saved JAR reviews.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SessionMethodsArgs {
    /// Saved JAR review ID. Repeat for two or more reviews.
    #[facet(args::named, default)]
    pub session: Vec<String>,
    /// Exact path to a class inside the JARs.
    #[facet(args::named)]
    pub path: String,
    /// Filter by method name, JVM descriptor or type of change.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Methods changed in every requested review or in a subset.
    #[facet(args::named)]
    pub coverage: Option<MethodCoverage>,
    /// Matching methods to skip.
    #[facet(args::named, default)]
    pub offset: usize,
    /// Number of methods to return, from 1 to 1000. Defaults to 100.
    #[facet(args::named)]
    pub limit: Option<usize>,
}

impl SessionMethodsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let sessions = self
            .session
            .into_iter()
            .map(SessionId::parse)
            .collect::<eyre::Result<Vec<_>>>()?;
        let path = RepoRelativePath::parse(self.path)?;
        Ok(CliOutput::facet(SessionMethodsOperation::page(
            &store,
            &sessions,
            &path,
            self.query.as_deref().unwrap_or_default(),
            self.coverage,
            self.offset,
            self.limit.unwrap_or(100),
        )?))
    }
}
