use crate::CliHost;
use crate::cli::output::CliOutput;
use crate::operations::WorkspaceOperation;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use std::path::Path;
use std::time::Duration;
use teamy_cancellation::CancellationScope;
use teamy_git_projects::ProjectQuery;
use teamy_git_projects::SourceSelection;

/// Find local Git and Cargo projects in the Teamy MFT index or explicit roots.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent status and output flags preserve the locator CLI"
)]
pub struct LocateArgs {
    /// Scan this directory directly. Repeat for multiple roots. Omit to use the published index.
    #[facet(args::named, default)]
    pub root: Vec<String>,
    /// Limit discovery to folders saved by workspace add.
    #[facet(args::named, default)]
    pub workspace: bool,
    /// Match any project name by substring, ignoring case and hyphen/underscore differences.
    #[facet(args::named, default)]
    pub name: Vec<String>,
    /// Match authors by case-insensitive substring.
    #[facet(args::named, default)]
    pub author: Vec<String>,
    /// Match an exact Git remote or Cargo link.
    #[facet(args::named, default)]
    pub url: Vec<String>,
    /// Require recent branch activity, for example 7days or 24h.
    #[facet(args::named)]
    pub activity: Option<String>,
    /// Include dirty and ahead information even without a state filter.
    #[facet(args::named, default)]
    pub status: bool,
    /// Require a local commit unreachable from any remote ref.
    #[facet(args::named, default)]
    pub ahead: bool,
    /// Require a staged, unstaged or non-ignored untracked change.
    #[facet(args::named, default)]
    pub dirty: bool,
    /// Require a local commit or a dirty worktree.
    #[facet(args::named, default)]
    pub ahead_or_dirty: bool,
    /// Require a current branch without an upstream.
    #[facet(args::named, default)]
    pub no_upstream: bool,
    /// Concurrent metadata workers (default 16, maximum 64, zero selects the maximum).
    #[facet(args::named)]
    pub enrichment_max_in_flight: Option<usize>,
    /// Minimum commits scanned for authors, default 1.
    #[facet(args::named)]
    pub author_min_commits: Option<usize>,
    /// Author scan time budget per repository in milliseconds, default 0.
    #[facet(args::named)]
    pub author_scan_budget_ms: Option<u64>,
    /// Commits between time checks, default 64.
    #[facet(args::named)]
    pub author_scan_chunk_size: Option<usize>,
    /// Emit a versioned catalogue with marker origins, checkout topology and coverage.
    #[facet(args::named, default)]
    pub catalogue: bool,
    /// Include projects inside the resolved Cargo home.
    #[facet(args::named, default)]
    pub include_cargo_cache: bool,
    /// Override Cargo home classification for this invocation.
    #[facet(args::named)]
    pub cargo_home: Option<String>,
}

impl LocateArgs {
    /// # Errors
    /// Fails on invalid roots, unavailable indexes, cancellation or discovery errors.
    pub fn invoke(self, cancel: &CancellationScope, host: &CliHost) -> eyre::Result<CliOutput> {
        let mut query = ProjectQuery::new(SourceSelection::resolve(
            self.cargo_home.as_deref().map(Path::new),
            self.include_cargo_cache,
        )?);
        query.roots = WorkspaceOperation::roots(
            &SessionStore::new(AppHome::resolve()?),
            self.workspace,
            self.root,
        )?;
        query.names = self.name;
        query.authors = self.author;
        query.urls = self.url;
        query.ahead = self.ahead;
        query.dirty = self.dirty;
        query.inspect_status = self.status;
        query.ahead_or_dirty = self.ahead_or_dirty;
        query.no_upstream = self.no_upstream;
        if let Some(value) = self.activity {
            query.within(&value)?;
        }
        if let Some(workers) = self.enrichment_max_in_flight {
            query.max_in_flight = if workers == 0 { 64 } else { workers };
        }
        if let Some(count) = self.author_min_commits {
            query.author_min_commits = count;
        }
        if let Some(ms) = self.author_scan_budget_ms {
            query.author_scan_budget = Duration::from_millis(ms);
        }
        if let Some(count) = self.author_scan_chunk_size {
            query.author_scan_chunk_size = count;
        }
        let entries = query.discover(cancel)?;
        if self.catalogue {
            let built = host.built_at.parse::<u128>()? * 1000;
            Ok(CliOutput::facet(query.catalogue(
                entries,
                host.version,
                host.revision,
                &built.to_string(),
            ))
            .prefer_json())
        } else {
            Ok(CliOutput::projects(entries))
        }
    }
}
