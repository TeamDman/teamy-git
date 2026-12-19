use crate::cli::output::CliOutput;
use crate::operations::ReviewPairsOperation;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;

/// List matching child directories and shared src folders without opening a review.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewPairsArgs {
    /// Older parent directory.
    #[facet(args::named)]
    pub base: String,
    /// Newer parent directory.
    #[facet(args::named)]
    pub head: String,
    /// Filter both matched and unmatched folder names.
    #[facet(args::named)]
    pub query: Option<String>,
}

impl ReviewPairsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let mut report =
            ReviewPairsOperation::execute(Path::new(&self.base), Path::new(&self.head))?;
        if let Some(query) = self.query {
            report.filter(&query);
        }
        Ok(CliOutput::facet(report))
    }
}
