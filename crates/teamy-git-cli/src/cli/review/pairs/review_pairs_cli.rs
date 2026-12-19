use crate::cli::output::CliOutput;
use crate::cli::review::TagMatchingArgs;
use crate::operations::ReviewPairsOperation;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;

/// List matching child directories or local tag and folder pairs without opening a review.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewPairsArgs {
    /// Older parent directory, or a local repository for --tag-prefix.
    #[facet(args::named)]
    pub base: String,
    /// Newer parent directory.
    #[facet(args::named)]
    pub head: String,
    #[facet(flatten, default)]
    pub tags: TagMatchingArgs,
    /// Filter both matched and unmatched folder names.
    #[facet(args::named)]
    pub query: Option<String>,
}

impl ReviewPairsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let mut report = ReviewPairsOperation::inspect(
            Path::new(&self.base),
            Path::new(&self.head),
            self.tags.parse()?.as_ref(),
        )?;
        if let Some(query) = self.query {
            report.filter(&query);
        }
        Ok(CliOutput::facet(report))
    }
}
