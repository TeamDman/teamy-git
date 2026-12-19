use super::CompareFilterArgs;
use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::operations::SessionCompareOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Group identical changes across saved reviews and find paths with different versions.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SessionCompareArgs {
    /// Saved session ID. Repeat for at least two different reviews.
    #[facet(args::named, default)]
    pub session: Vec<String>,
    #[facet(flatten)]
    pub filter: CompareFilterArgs,
    /// Matching paths to skip.
    #[facet(args::named, default)]
    pub offset: usize,
    /// Paths to return, from 1 to 1000. Defaults to 100.
    #[facet(args::named)]
    pub limit: Option<usize>,
}

impl SessionCompareArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let sessions = self
            .session
            .into_iter()
            .map(SessionId::parse)
            .collect::<eyre::Result<Vec<_>>>()?;
        let filter = self.filter.into_filter()?;
        let report = SessionCompareOperation::page(
            &store,
            &sessions,
            filter,
            self.offset,
            self.limit.unwrap_or(100),
        )?;
        Ok(CliOutput::facet(report))
    }
}
