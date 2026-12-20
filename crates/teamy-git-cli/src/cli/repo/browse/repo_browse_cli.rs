use crate::cli::output::CliOutput;
use crate::operations::RepoBrowseOperation;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;

/// List folders and Git markers one level below a path, plus Windows drive roots.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct RepoBrowseArgs {
    /// Directory to browse (defaults to the current directory). D: opens the drive root.
    #[facet(args::named)]
    pub path: Option<String>,
    /// Also list local .jar files. A JAR path opens its parent directory.
    #[facet(args::named, default)]
    pub jars: bool,
    /// Require every search word to match a folder or JAR name.
    #[facet(args::named)]
    pub query: Option<String>,
}

impl RepoBrowseArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(RepoBrowseOperation::search(
            Path::new(self.path.as_deref().unwrap_or(".")),
            self.jars,
            self.query.as_deref().unwrap_or_default(),
        )?))
    }
}
