use crate::cli::output::CliOutput;
use crate::cli::review::TagMatchingArgs;
use crate::operations::ReviewBatchOperation;
use crate::operations::ReviewBatchRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

/// Pin matching folders or JARs as separate reviews and reuse identical batch snapshots.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewBatchArgs {
    /// Older parent directory, or a local repository for --tag-prefix.
    #[facet(args::named)]
    pub base: String,
    /// Parent containing the newer versions.
    #[facet(args::named)]
    pub head: String,
    #[facet(flatten, default)]
    pub tags: TagMatchingArgs,
    /// Exact child or shared src path from review pairs. Repeat for at least two pairs.
    #[facet(args::named, default)]
    pub pair: Vec<String>,
    /// With --pair, match two JAR paths containing one * folder each.
    #[facet(args::named, default)]
    pub jars: bool,
    /// Choose every matching JAR pair from review pairs --jars. Implies --jars.
    #[facet(args::named, default)]
    pub all_jars: bool,
    /// Choose every listed src path, skipping pairs without one.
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
        let tags = self.tags.parse()?;
        let result = if self.jars || self.all_jars {
            eyre::ensure!(tags.is_none(), "Choose JARs or tag matching.");
            ReviewBatchOperation::execute_jars(
                &store,
                &request,
                self.all_jars,
                cancel,
                |_, _, _| {},
            )?
        } else {
            ReviewBatchOperation::execute_with_tags(
                &store,
                &request,
                tags.as_ref(),
                cancel,
                |_, _, _| {},
            )?
        };
        Ok(CliOutput::facet(result))
    }
}
