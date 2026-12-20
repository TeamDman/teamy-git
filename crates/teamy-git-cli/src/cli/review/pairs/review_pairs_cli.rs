use crate::cli::output::CliOutput;
use crate::cli::review::TagMatchingArgs;
use crate::operations::ReviewPairsOperation;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;

/// Preview pairs of folders, local tags or JAR builds without opening a review.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewPairsArgs {
    /// Older parent directory, or a local repository for --tag-prefix.
    #[facet(args::named)]
    pub base: String,
    /// Newer parent directory.
    #[facet(args::named)]
    pub head: String,
    /// Match two exact JAR paths with a single * folder in each, e.g. 'old/*/build/libs/app.jar'.
    #[facet(args::named, default)]
    pub jars: bool,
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
        let (base, head) = (Path::new(&self.base), Path::new(&self.head));
        let tags = self.tags.parse()?;
        let mut report = if self.jars {
            eyre::ensure!(tags.is_none(), "Choose --jars or tag matching.");
            ReviewPairsOperation::jars(base, head)?
        } else {
            ReviewPairsOperation::inspect(base, head, tags.as_ref())?
        };
        if let Some(query) = self.query {
            report.filter(&query);
        }
        Ok(CliOutput::facet(report))
    }
}
