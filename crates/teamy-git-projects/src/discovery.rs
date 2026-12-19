use crate::CargoCacheKind;
use crate::Catalogue;
use crate::CatalogueCoverage;
use crate::CatalogueEntry;
use crate::CatalogueProvenance;
use crate::DiscoveredProject;
use crate::GitProject;
use crate::MarkerGroup;
use crate::MarkerKind;
use crate::ProjectQuery;
use crate::normalized_metadata_path;
use chrono::DateTime;
use chrono::Utc;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::SystemTime;
use teamy_cancellation::CancellationScope;

impl ProjectQuery {
    /// Collect marker evidence and enrich matching projects. Results are
    /// ordered by directory irrespective of worker completion order.
    /// # Errors
    /// Fails on invalid roots, failed index queries, cancellation or worker failure.
    pub fn discover(&self, cancel: &CancellationScope) -> eyre::Result<Vec<CatalogueEntry>> {
        let now = SystemTime::now();
        let groups = MarkerGroup::collect(self, cancel)?;
        tracing::debug!(candidates = groups.len(), "Project markers collected");
        let index = AtomicUsize::new(0);
        let worker = || -> eyre::Result<Vec<(usize, CatalogueEntry)>> {
            let mut results = Vec::new();
            loop {
                cancel.bail_if_cancelled()?;
                let i = index.fetch_add(1, Ordering::Relaxed);
                let Some(group) = groups.get(i) else { break };
                if let Some(entry) = self.enrich(group, now, cancel)? {
                    results.push((i, entry));
                }
            }
            Ok(results)
        };
        let mut found = thread::scope(|scope| -> eyre::Result<Vec<_>> {
            let mut tasks = Vec::new();
            for _ in 0..self.max_in_flight.clamp(1, 64).min(groups.len()) {
                tasks.push(
                    thread::Builder::new()
                        .name("project-discovery".into())
                        .spawn_scoped(scope, worker)?,
                );
            }
            let mut results = Vec::new();
            for task in tasks {
                results.extend(task.join().map_err(|panic| {
                    eyre::eyre!("project discovery worker failed: {panic:?}")
                })??);
            }
            Ok(results)
        })?;
        cancel.bail_if_cancelled()?;
        found.sort_unstable_by_key(|(i, _)| *i);
        let mut projects: Vec<_> = found.into_iter().map(|(_, e)| e).collect();
        Self::link_packages(&mut projects);
        Ok(projects)
    }

    fn enrich(
        &self,
        group: &MarkerGroup,
        now: SystemTime,
        cancel: &CancellationScope,
    ) -> eyre::Result<Option<CatalogueEntry>> {
        let Some(mut entry) = group.entry(self) else {
            return Ok(None);
        };
        let git = entry
            .markers
            .iter()
            .any(|m| m.kind != MarkerKind::CargoManifest);
        let repo = git.then(|| GitProject::open(&group.dir).ok()).flatten();
        if let Some(repo) = &repo {
            repo.metadata(&mut entry, self, cancel)?;
        } else if git {
            entry.unknowns.push("Git marker could not be opened".into());
        }
        if !self.metadata_matches(&entry.project) {
            return Ok(None);
        }
        if self.no_upstream && repo.as_ref().and_then(GitProject::has_upstream) != Some(false) {
            return Ok(None);
        }
        cancel.bail_if_cancelled()?;
        let activity = repo.as_ref().and_then(|r| r.state(&mut entry, now, self));
        if self
            .activity_cutoff
            .is_some_and(|cutoff| activity.is_none_or(|t| t < cutoff))
            || !self.status_matches(&entry.project)
        {
            return Ok(None);
        }
        entry.project.sort_and_deduplicate();
        entry.repository_url_hints.sort();
        entry.repository_url_hints.dedup();
        if entry.project.is_dirty.is_none() {
            entry.unknowns.push("dirty state unknown".into());
        }
        if entry.project.is_ahead.is_none() {
            entry.unknowns.push("ahead state unknown".into());
        }
        entry
            .unknowns
            .push("Visibility and release audience are unknown".into());
        entry
            .unknowns
            .push("Bounded author history may omit contributors".into());
        Ok(Some(entry))
    }

    fn metadata_matches(&self, project: &DiscoveredProject) -> bool {
        (self.names.is_empty() && self.authors.is_empty() && self.urls.is_empty())
            || project.names.iter().any(|n| self.name_matches(n))
            || self.authors.iter().any(|a| {
                let needle = a.trim().to_lowercase();
                !needle.is_empty()
                    && project
                        .authors
                        .iter()
                        .any(|author| author.to_lowercase().contains(&needle))
            })
            || self.urls.iter().any(|u| project.outlinks.contains(u))
    }

    fn status_matches(&self, project: &DiscoveredProject) -> bool {
        let dirty = project.is_dirty == Some(true);
        let ahead = project.is_ahead == Some(true);
        (!self.dirty || dirty) && (!self.ahead || ahead) && (!self.ahead_or_dirty || dirty || ahead)
    }

    fn link_packages(entries: &mut [CatalogueEntry]) {
        let roots = entries
            .iter()
            .flat_map(|e| &e.topology)
            .filter_map(|t| t.worktree_root.as_ref())
            .map(|p| (normalized_metadata_path(Path::new(p)), p.clone()))
            .collect::<BTreeMap<_, _>>();
        for entry in entries {
            entry.containing_checkout = Path::new(&entry.project.path_on_disk)
                .ancestors()
                .find_map(|p| roots.get(&normalized_metadata_path(p)).cloned());
            entry.source_kind = match entry.cache_kind {
                Some(CargoCacheKind::RegistrySource) => "cached_crate_source",
                Some(CargoCacheKind::GitCheckout) => "cached_git_checkout",
                Some(CargoCacheKind::OtherCargoHomeLocation) => "other_cargo_home_location",
                None if entry.topology.iter().any(|t| t.worktree_root.is_some()) => {
                    "existing_checkout"
                }
                None if !entry.topology.is_empty() => "existing_git_repository",
                None if entry.containing_checkout.is_some() => "existing_checkout_package",
                None => "existing_source_project",
            }
            .into();
        }
    }

    #[must_use]
    pub fn catalogue(
        &self,
        projects: Vec<CatalogueEntry>,
        version: &str,
        revision: &str,
        built: &str,
    ) -> Catalogue {
        let indexed = self.roots.is_empty();
        let generated: DateTime<Utc> = SystemTime::now().into();
        Catalogue {
            version:1, generated_at:generated.to_rfc3339(),
            provenance:CatalogueProvenance {
                executable_version:version.to_owned(),executable_revision:revision.to_owned(),
                executable_build_unix_ms:built.to_owned(),
                cargo_home:self.selection.cargo_home.to_string_lossy().into_owned(),
                include_cargo_cache:self.selection.include_cargo_cache,
                author_min_commits:self.author_min_commits,
                author_scan_budget_ms:u64::try_from(self.author_scan_budget.as_millis()).unwrap_or(u64::MAX),
            },
            coverage:CatalogueCoverage{
                backend: if indexed {"teamy_mft_published_index"} else {"explicit_roots"}.into(),
                index_freshness: if indexed {"unknown"} else {"not_used"}.into(),
                index_completeness:if indexed {"unknown"} else {"not_used"}.into(),
                bare_repository_discovery:"not_supported".into(),
                author_completeness:"bounded_head_history_plus_manifest_metadata".into(),
                classification:"local_report_unreviewed".into(),
                limitations:vec![
                    if indexed {"Only published .git and Cargo.toml markers are considered. Index freshness is unknown."}
                    else {"Direct scans skip links, junctions, node_modules, Cargo target caches and inaccessible descendants."}.into(),
                    "Multiple packages can share a checkout. Associations cover emitted checkouts only.".into(),
                    "Local repository metadata does not establish visibility. Status omits external filter commands and nested submodule checks.".into(),
                    "Remote links containing credentials, queries or fragments are omitted.".into(),
                ]
            },
            projects,
        }
    }
}
