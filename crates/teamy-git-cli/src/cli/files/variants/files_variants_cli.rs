use crate::cli::files::ClassSelectionArgs;
use crate::cli::output::CliOutput;
use crate::domain::DiffSide;
use crate::domain::EolMode;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::DiffOptions;
use crate::operations::FilesVariantsOperation;
use crate::operations::FilesVariantsRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Diff two versions of one changed path. Class views support bytecode and raw.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesVariantsArgs {
    /// Session to show on the left (base line numbers).
    #[facet(args::named)]
    pub left: String,
    /// Session to show on the right (head line numbers).
    #[facet(args::named)]
    pub right: String,
    /// Changed destination path shared by both reviews.
    #[facet(args::named)]
    pub path: String,
    /// Compare both heads (default), or both merge bases using the original paths.
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// Include this many context lines around each change. Default to the full file.
    #[facet(args::named)]
    pub context: Option<usize>,
    /// Compare exact endings (default) or align CRLF with LF (ignore-crlf).
    #[facet(args::named)]
    pub eol: Option<EolMode>,
    /// Include syntax token ranges.
    #[facet(args::named, default)]
    pub syntax: bool,
    /// Mark changed ranges within paired replacement lines.
    #[facet(args::named, default)]
    pub inline: bool,
    /// Align the left and right line indices. Implies --inline.
    #[facet(args::named, default)]
    pub split: bool,
    /// Narrow a JAR comparison to raw bytes or one changed method.
    #[facet(flatten, default)]
    pub evidence: ClassSelectionArgs,
}

impl FilesVariantsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        Ok(CliOutput::facet(FilesVariantsOperation::execute(
            &store,
            &FilesVariantsRequest {
                left: SessionId::parse(self.left)?,
                right: SessionId::parse(self.right)?,
                path: RepoRelativePath::parse(self.path)?,
                side: self.side.unwrap_or_default(),
                class: self.evidence.parse()?,
                options: DiffOptions {
                    syntax: self.syntax,
                    inline: self.inline,
                    split: self.split,
                    eol: self.eol.unwrap_or_default(),
                    context: self.context,
                },
            },
        )?))
    }
}
