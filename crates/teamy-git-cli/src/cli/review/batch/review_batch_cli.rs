use crate::cli::output::CliOutput;
use crate::operations::ReviewBatchOperation;
use crate::operations::ReviewBatchRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

/// Pin matching folder pairs as separate reviews and reuse identical batch snapshots.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewBatchArgs {
    /// Parent containing the older versions.
    #[facet(args::named)]
    pub base: String,
    /// Parent containing the newer versions.
    #[facet(args::named)]
    pub head: String,
    /// Exact child or shared src path from review pairs. Repeat for at least two pairs.
    #[facet(args::named, default)]
    pub pair: Vec<String>,
    /// Compare every shared src directory. Skips pairs without src on both sides.
    #[facet(args::named, default)]
    pub all_sources: bool,
}

impl ReviewBatchArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        let request = ReviewBatchRequest {
            base: self.base.into(),
            head: self.head.into(),
            pairs: self.pair,
            all_sources: self.all_sources,
        };
        let store = SessionStore::new(AppHome::resolve()?);
        Ok(CliOutput::facet(ReviewBatchOperation::execute(
            &store,
            &request,
            cancel,
            |_, _, _| {},
        )?))
    }
}
