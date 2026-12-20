use crate::cli::output::CliOutput;
use crate::domain::DefinitionScope;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::operations::FilesDefinitionsOperation;
use crate::operations::FilesDefinitionsReport;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Find exact declarations at the pinned head or list a file’s symbols.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesDefinitionsArgs {
    /// Session whose pinned head blobs should be searched.
    #[facet(args::named)]
    pub session: String,
    /// Exact, case-sensitive symbol name. Omit with --path for a file outline.
    #[facet(args::named)]
    pub symbol: Option<String>,
    /// auto (default) tries changes first, changed stays in the diff, head includes unchanged files.
    #[facet(args::named)]
    pub scope: Option<DefinitionScope>,
    /// Search just this path in the selected scope.
    #[facet(args::named)]
    pub path: Option<String>,
    /// Filter a file outline by words from a name, kind, Java type list or template branch.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Ask local teamy-llm for a suggestion among 2–20 matches.
    #[facet(args::named, default)]
    pub rank: bool,
    /// Changed path containing the call site. Requires --rank and --line.
    #[facet(args::named)]
    pub from: Option<String>,
    /// One-based head line containing the exact name.
    #[facet(args::named)]
    pub line: Option<usize>,
}

impl FilesDefinitionsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let origin = match (self.rank, self.from, self.line) {
            (false, None, None) => None,
            (true, Some(path), Some(n)) if n > 0 && self.symbol.is_some() => {
                Some((RepoRelativePath::parse(path)?, n))
            }
            _ => {
                eyre::bail!(
                    "Local ranking requires --rank --symbol NAME --from PATH --line NUMBER"
                );
            }
        };
        if let Some(query) = &self.query {
            eyre::ensure!(
                self.path.is_some() && self.symbol.is_none(),
                "Use --query with a file --path and no --symbol."
            );
            FilesDefinitionsReport::validate_query(query)?;
        }
        let store = SessionStore::new(AppHome::resolve()?);
        let mut report = FilesDefinitionsOperation::search(
            &store,
            SessionId::parse(self.session)?,
            self.symbol,
            self.path.map(RepoRelativePath::parse).transpose()?,
            self.scope.unwrap_or_default(),
        )?;
        if let Some(query) = self.query {
            report.filter_outline(query)?;
        }
        let report = match origin {
            Some((from, line)) => {
                FilesDefinitionsOperation::rank(store, report, from, line).await?
            }
            None => report,
        };
        Ok(CliOutput::facet(report))
    }
}
