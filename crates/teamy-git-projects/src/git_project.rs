use crate::CatalogueEntry;
use crate::GitTopology;
use crate::ProjectQuery;
use eyre::Result;
use gix::ObjectId;
use gix::Repository;
use gix::bstr::ByteSlice;
use gix::open::Options;
use gix::progress::Discard;
use gix::reference::iter::Iter;
use gix::revision::walk::Sorting;
use gix::status::Item;
use gix::status::UntrackedFiles;
use gix::status::index_worktree::iter::Summary;
use gix::traverse::commit::simple::CommitTimeOrder;
use std::path::Path;
use std::time::Instant;
use std::time::SystemTime;
use teamy_cancellation::CancellationScope;

/// Repository handles stay on the worker thread that opened them.
/// Opening by exact path avoids reporting a parent for a stale marker.
#[derive(Debug)]
pub(crate) struct GitProject(Repository);

impl GitProject {
    pub fn open(dir: &Path) -> Result<Self> {
        let options = Options::isolated()
            .filter_config_section(|_| false)
            .config_overrides([
                "core.useReplaceRefs=false",
                "gitoxide.objects.noReplace=true",
            ]);
        let repo = gix::open_opts(dir, options)?;
        Ok(Self(repo))
    }

    pub fn metadata(
        &self,
        entry: &mut CatalogueEntry,
        query: &ProjectQuery,
        cancel: &CancellationScope,
    ) -> Result<()> {
        let repo = &self.0;
        let display = |path: &Path| path.to_string_lossy().into_owned();
        entry.topology.push(GitTopology {
            worktree_root: repo.workdir().map(display),
            git_dir: display(repo.git_dir()),
            common_dir: display(repo.common_dir()),
            linked_worktree: repo.git_dir() != repo.common_dir(),
            bare: repo.is_bare(),
        });
        // Treat remotes as data. We intentionally prohibit command-capable
        // config sections when opening repositories, including filter drivers.
        let config = repo.config_snapshot();
        for section in config
            .plumbing()
            .sections_by_name("remote")
            .into_iter()
            .flatten()
        {
            for url in section
                .values("url")
                .into_iter()
                .chain(section.values("pushurl"))
            {
                entry
                    .project
                    .add_url(&url.to_str_lossy(), true, &mut entry.repository_url_hints);
            }
        }
        self.authors(query, cancel, &mut entry.project.authors)
    }

    fn authors(
        &self,
        query: &ProjectQuery,
        cancel: &CancellationScope,
        authors: &mut Vec<String>,
    ) -> Result<()> {
        let repo = &self.0;
        let Ok(head) = repo.head_id() else {
            return Ok(());
        };
        let Ok(mut walk) = repo
            .rev_walk([head.detach()])
            .sorting(Sorting::ByCommitTime(CommitTimeOrder::default()))
            .all()
        else {
            return Ok(());
        };
        let started = Instant::now();
        let mut seen = 0;
        while seen < query.author_min_commits || started.elapsed() < query.author_scan_budget {
            let chunk = query.author_scan_chunk_size.max(1);
            let remaining = query.author_min_commits.saturating_sub(seen);
            for _ in 0..if remaining == 0 {
                chunk
            } else {
                chunk.min(remaining)
            } {
                cancel.bail_if_cancelled()?;
                let Some(info) = walk.next() else {
                    return Ok(());
                };
                seen += 1;
                let Ok(info) = info else { continue };
                let Ok(commit) = info.object() else { continue };
                let Ok(author) = commit.author() else {
                    continue;
                };
                let name = author.name.to_str_lossy();
                let email = author.email.to_str_lossy();
                match (name.trim(), email.trim()) {
                    ("", "") => (),
                    (name, "") => authors.push(name.to_owned()),
                    ("", email) => authors.push(format!("<{email}>")),
                    (name, email) => authors.push(format!("{name} <{email}>")),
                }
            }
        }
        Ok(())
    }

    pub fn has_upstream(&self) -> Option<bool> {
        let Some(head) = self.0.head_name().ok()? else {
            return Some(false);
        };
        let config = self.0.config_snapshot();
        let configured = config
            .plumbing()
            .section("branch", Some(head.shorten()))
            .is_ok_and(|section| {
                section.value("remote").is_some_and(|s| !s.is_empty())
                    && section.value("merge").is_some_and(|s| !s.is_empty())
            });
        Some(configured)
    }

    /// Errors are kept distinct from clean worktrees and fully pushed branches.
    pub fn state(
        &self,
        entry: &mut CatalogueEntry,
        now: SystemTime,
        query: &ProjectQuery,
    ) -> Option<SystemTime> {
        if (query.inspect_status || query.dirty || query.ahead_or_dirty)
            && !self.0.is_bare()
            && let Ok(reason) = self.dirty()
        {
            entry.project.is_dirty = Some(reason.is_some());
            entry.project.dirty_reason = reason;
        }
        let (local, remote) = self.tips().ok()?;
        if (query.inspect_status || query.ahead || query.ahead_or_dirty)
            && let Ok(reason) = self.ahead(&local, &remote)
        {
            entry.project.is_ahead = Some(reason.is_some());
            entry.project.ahead_reason = reason;
        }
        let newest = local
            .iter()
            .chain(&remote)
            .filter_map(|id| {
                self.0
                    .find_commit(*id)
                    .ok()?
                    .time()
                    .ok()
                    .map(|time| time.seconds)
            })
            .max()?;
        entry.project.set_activity(newest, now)
    }

    fn tips(&self) -> Result<(Vec<ObjectId>, Vec<ObjectId>)> {
        let refs = self.0.references()?;
        let ids = |iter: Iter<'_, '_>| -> Result<Vec<ObjectId>> {
            iter.map(|reference| Ok(reference?.into_fully_peeled_id()?.detach()))
                .collect()
        };
        let mut local = ids(refs.local_branches()?)?;
        let remote = ids(refs.remote_branches()?)?;
        if let Ok(head) = self.0.head_id()
            && !local.contains(&head.detach())
        {
            local.push(head.detach());
        }
        Ok((local, remote))
    }

    fn ahead(&self, local: &[ObjectId], remote: &[ObjectId]) -> Result<Option<String>> {
        if local.is_empty() {
            return Ok(None);
        }
        let mut walk = self
            .0
            .rev_walk(local.iter().copied())
            .with_hidden(remote.iter().copied())
            .all()?;
        let Some(info) = walk.next().transpose()? else {
            return Ok(None);
        };
        let commit = info.id;
        Ok(Some(if remote.is_empty() {
            format!("local commit {commit} exists, but no remote refs were found")
        } else {
            format!("local commit {commit} is not reachable from any remote ref")
        }))
    }

    fn dirty(&self) -> Result<Option<String>> {
        let items = self
            .0
            .status(Discard)?
            .index_worktree_submodules(None)
            .untracked_files(UntrackedFiles::Files)
            .into_iter(Vec::new())?;
        for result in items {
            match result? {
                Item::TreeIndex(change) => {
                    return Ok(Some(format!(
                        "staged change: {}",
                        change.location().to_str_lossy()
                    )));
                }
                Item::IndexWorktree(change) => {
                    let Some(summary) = change.summary() else {
                        continue;
                    };
                    let reason = match summary {
                        Summary::Removed => "tracked file removed",
                        Summary::Added => "untracked file",
                        Summary::Modified => "tracked file modified",
                        Summary::TypeChange => "tracked file type changed",
                        Summary::Renamed => "tracked file renamed",
                        Summary::Copied => "tracked file copied",
                        Summary::IntentToAdd => "intent-to-add entry",
                        Summary::Conflict => "conflicted index entry",
                    };
                    return Ok(Some(format!(
                        "{reason}: {}",
                        change.rela_path().to_str_lossy()
                    )));
                }
            }
        }
        Ok(None)
    }
}
