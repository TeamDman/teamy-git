use crate::cli::files::ClassSelectionArgs;
use crate::cli::output::CliOutput;
use crate::domain::EolMode;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::DiffOptions;
use crate::operations::FilesDiffOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

/// Read the pinned text diff, including removed lines. Output contains source code.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesDiffArgs {
    /// Review session ID.
    #[facet(args::named)]
    pub session: String,
    /// Changed path relative to the review root.
    #[facet(args::named)]
    pub path: String,
    /// Keep this many unchanged lines around changes. Omit for the full file.
    #[facet(args::named)]
    pub context: Option<usize>,
    /// Compare exact endings (default) or align CRLF with LF (ignore-crlf).
    #[facet(args::named)]
    pub eol: Option<EolMode>,
    /// Include syntax spans with UTF-8 byte offsets relative to each line.
    #[facet(args::named, default)]
    pub syntax: bool,
    /// Include paired replacement lines and within-line UTF-8 edit ranges.
    #[facet(args::named, default)]
    pub inline: bool,
    /// Include aligned base and head indices into the returned lines. Implies --inline.
    #[facet(args::named, default)]
    pub split: bool,
    #[facet(flatten, default)]
    pub evidence: ClassSelectionArgs,
}

impl FilesDiffArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let selection = self.evidence.parse()?;
        Ok(CliOutput::facet(FilesDiffOperation::with_cancellation(
            &store,
            SessionId::parse(self.session)?,
            &RepoRelativePath::parse(self.path)?,
            DiffOptions {
                context: self.context,
                syntax: self.syntax,
                inline: self.inline,
                split: self.split,
                eol: self.eol.unwrap_or_default(),
            },
            selection.as_ref(),
            Some(cancel),
        )?))
    }
}
