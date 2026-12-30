use super::RepoActivityEntry;
use super::ReposActivityDiscovery;
use super::ReposActivityReport;
use super::ReposActivityRequest;
use super::repo_activity_inspect_outcome::RepoActivityInspectOutcome;
use crate::domain::CheckoutKind;
use crate::domain::RepoDirtySummary;
use crate::domain::RepoSyncStatus;
use chrono::DateTime;
use chrono::Utc;
use gix::ObjectId;
use gix::Repository;
use gix::bstr::ByteSlice;
use gix::config::Source;
use gix::open;
use gix::progress::Discard;
use gix::revision::walk::Sorting;
use gix::status::Item;
use gix::status::UntrackedFiles;
use gix::status::index_worktree::iter::Summary;
use gix::status::tree_index::TrackRenames;
use gix::traverse::commit::simple::CommitTimeOrder;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;
use std::time::Instant;
use teamy_cancellation::CancellationScope;

const SLOW_ACTIVITY_SCAN_BUDGET: Duration = Duration::from_secs(15);
const CANCEL_CHECK_INTERVAL: usize = 64;

/// Discovers local Git checkouts and inspects recent commits, upstream sync, and dirty state.
#[derive(Debug)]
pub struct ReposActivityOperation;

impl ReposActivityOperation {
    /// Discover local checkouts, inspect activity in bounded parallel workers, and return
    /// matching repositories sorted newest-activity-first.
    ///
    /// # Errors
    /// Propagates discovery, validation, cancellation, and worker failures.
    pub fn execute(
        request: &ReposActivityRequest,
        cancel: &CancellationScope,
    ) -> eyre::Result<ReposActivityReport> {
        let mut report = Self::execute_at(request, Utc::now(), cancel)?;
        report.generated_at = Utc::now();
        Ok(report)
    }

    /// Execute the operation against an explicit reference timestamp `now`.
    ///
    /// # Errors
    /// Propagates discovery, validation, cancellation, and worker failures.
    pub fn execute_at(
        request: &ReposActivityRequest,
        now: DateTime<Utc>,
        cancel: &CancellationScope,
    ) -> eyre::Result<ReposActivityReport> {
        let started = Instant::now();
        let cutoff = request
            .window
            .as_ref()
            .map(|window| window.cutoff_before(now))
            .transpose()?;
        let (discovery_source, candidates) =
            ReposActivityDiscovery::discover(&request.roots, request.drive.as_deref(), cancel)?;
        let discovered_count = candidates.len();

        let (entries, inspected_count, skipped_count) = Self::inspect_all(
            &candidates,
            cutoff,
            request.dirty_only,
            request.max_in_flight.clamp(1, 64),
            cancel,
        )?;

        let mut matching: Vec<RepoActivityEntry> = entries
            .into_iter()
            .filter(|entry| {
                if let Some(cutoff_at) = cutoff
                    && entry.last_activity_at.is_none_or(|ts| ts < cutoff_at)
                {
                    return false;
                }
                if request.dirty_only && !entry.dirty.is_dirty {
                    return false;
                }
                if request.unpushed_only && !entry.sync.is_unpushed() {
                    return false;
                }
                true
            })
            .collect();

        matching.sort_by(|left, right| {
            right
                .last_activity_at
                .cmp(&left.last_activity_at)
                .then_with(|| {
                    left.name
                        .to_ascii_lowercase()
                        .cmp(&right.name.to_ascii_lowercase())
                })
                .then_with(|| left.path.cmp(&right.path))
        });

        let total_matching = matching.len();
        if let Some(limit) = request.limit {
            matching.truncate(limit);
        }

        let elapsed = started.elapsed();
        if elapsed > SLOW_ACTIVITY_SCAN_BUDGET {
            tracing::warn!(
                elapsed_ms = elapsed.as_millis(),
                budget_ms = SLOW_ACTIVITY_SCAN_BUDGET.as_millis(),
                discovered_count,
                inspected_count,
                skipped_count,
                discovery_source = discovery_source.as_str(),
                "repos activity scan exceeded completion budget"
            );
        } else {
            tracing::debug!(
                elapsed_ms = elapsed.as_millis(),
                discovered_count,
                inspected_count,
                skipped_count,
                total_matching,
                discovery_source = discovery_source.as_str(),
                "repos activity scan completed"
            );
        }

        Ok(ReposActivityReport {
            generated_at: now,
            discovery_source,
            since: request.window.map(|window| window.to_string()),
            cutoff_at: cutoff,
            dirty_only: request.dirty_only,
            unpushed_only: request.unpushed_only,
            discovered_count,
            inspected_count,
            skipped_count,
            total_matching,
            repositories: matching,
        })
    }

    fn inspect_all(
        candidates: &[PathBuf],
        cutoff: Option<DateTime<Utc>>,
        dirty_only: bool,
        max_in_flight: usize,
        cancel: &CancellationScope,
    ) -> eyre::Result<(Vec<RepoActivityEntry>, usize, usize)> {
        if candidates.is_empty() {
            return Ok((Vec::new(), 0, 0));
        }
        let next_index = AtomicUsize::new(0);
        let worker_count = max_in_flight.min(candidates.len()).max(1);

        let worker = || -> eyre::Result<(Vec<RepoActivityEntry>, usize, usize)> {
            let mut inspected = Vec::new();
            let mut inspected_total = 0usize;
            let mut skipped = 0usize;
            loop {
                cancel.bail_if_cancelled()?;
                let index = next_index.fetch_add(1, Ordering::Relaxed);
                let Some(path) = candidates.get(index) else {
                    break;
                };
                match Self::inspect_repository_filtered(path, cutoff, dirty_only, cancel) {
                    Ok(RepoActivityInspectOutcome::Matched(entry)) => {
                        inspected_total += 1;
                        inspected.push(*entry);
                    }
                    Ok(RepoActivityInspectOutcome::FilteredOut) => {
                        inspected_total += 1;
                    }
                    Ok(RepoActivityInspectOutcome::Skipped) => skipped += 1,
                    Err(error) => {
                        if cancel.is_cancelled() {
                            cancel.bail_if_cancelled()?;
                        }
                        tracing::debug!(
                            path = %path.display(),
                            error = %error,
                            "skipping unreadable repository during activity inspection"
                        );
                        skipped += 1;
                    }
                }
            }
            Ok((inspected, inspected_total, skipped))
        };

        let mut entries = Vec::with_capacity(candidates.len());
        let mut inspected_total = 0usize;
        let mut skipped_total = 0usize;
        thread::scope(|scope| -> eyre::Result<()> {
            let mut handles = Vec::with_capacity(worker_count);
            for _ in 0..worker_count {
                handles.push(
                    thread::Builder::new()
                        .name("repo-activity-inspect".into())
                        .spawn_scoped(scope, worker)?,
                );
            }
            for handle in handles {
                let (part, count, skipped) = handle.join().map_err(|panic| {
                    eyre::eyre!("repo activity inspection worker panicked: {panic:?}")
                })??;
                entries.extend(part);
                inspected_total += count;
                skipped_total += skipped;
            }
            Ok(())
        })?;
        cancel.bail_if_cancelled()?;
        Ok((entries, inspected_total, skipped_total))
    }

    /// Inspect one local Git checkout without mutating it. Returns `Ok(None)` for bare repositories.
    ///
    /// # Errors
    /// Returns an error if the repository cannot be opened or inspected, or if cancelled.
    pub fn inspect_repository(
        path: &Path,
        cutoff: Option<DateTime<Utc>>,
        cancel: &CancellationScope,
    ) -> eyre::Result<Option<RepoActivityEntry>> {
        match Self::inspect_repository_inner(path, cutoff, false, false, cancel)? {
            RepoActivityInspectOutcome::Matched(entry) => Ok(Some(*entry)),
            RepoActivityInspectOutcome::FilteredOut | RepoActivityInspectOutcome::Skipped => {
                Ok(None)
            }
        }
    }

    fn inspect_repository_filtered(
        path: &Path,
        cutoff: Option<DateTime<Utc>>,
        dirty_only: bool,
        cancel: &CancellationScope,
    ) -> eyre::Result<RepoActivityInspectOutcome> {
        Self::inspect_repository_inner(path, cutoff, dirty_only, true, cancel)
    }

    fn inspect_repository_inner(
        path: &Path,
        cutoff: Option<DateTime<Utc>>,
        dirty_only: bool,
        short_circuit_filters: bool,
        cancel: &CancellationScope,
    ) -> eyre::Result<RepoActivityInspectOutcome> {
        // Keep inspection strictly read-only: allow only our API config overrides so
        // command-capable sections in `.git/config` stay disabled while explicit
        // `core.symlinks` prevents `gix::status` from creating temporary probe symlinks
        // in repository worktrees.
        let options = open::Options::isolated()
            .filter_config_section(|meta| matches!(meta.source, Source::Api))
            .config_overrides([
                "core.useReplaceRefs=false",
                "gitoxide.objects.noReplace=true",
                if cfg!(windows) {
                    "core.symlinks=false"
                } else {
                    "core.symlinks=true"
                },
                if cfg!(windows) {
                    "core.filemode=false"
                } else {
                    "core.filemode=true"
                },
                if cfg!(windows) {
                    "core.ignorecase=true"
                } else {
                    "core.ignorecase=false"
                },
            ]);
        let repo = gix::open_opts(path, options)?;
        if repo.is_bare() {
            return Ok(RepoActivityInspectOutcome::Skipped);
        }

        let head = repo.head()?;
        let head_ref_name = head
            .referent_name()
            .map(|name| name.shorten().to_str_lossy().into_owned());
        let head_oid = head.id().map(gix::Id::detach);

        let (latest_commit_at, latest_commit_subject) = match head_oid {
            Some(oid) => Self::head_commit_summary(&repo, oid)?,
            None => (None, None),
        };

        let dirty = Self::inspect_dirty(&repo, cancel)?;
        let last_activity_at = match (latest_commit_at, dirty.dirty_modified_at) {
            (Some(commit_at), Some(dirty_at)) => Some(commit_at.max(dirty_at)),
            (Some(commit_at), None) => Some(commit_at),
            (None, Some(dirty_at)) => Some(dirty_at),
            (None, None) => None,
        };

        if short_circuit_filters {
            if dirty_only && !dirty.is_dirty {
                return Ok(RepoActivityInspectOutcome::FilteredOut);
            }
            if let Some(cutoff_at) = cutoff
                && last_activity_at.is_none_or(|ts| ts < cutoff_at)
            {
                return Ok(RepoActivityInspectOutcome::FilteredOut);
            }
        }

        let canonical_path = repo
            .workdir()
            .and_then(|dir| fs::canonicalize(dir).ok())
            .or_else(|| fs::canonicalize(path).ok())
            .unwrap_or_else(|| path.to_path_buf());
        let display_path = ReposActivityDiscovery::strip_verbatim_prefix(canonical_path);
        let name = display_path
            .file_name()
            .and_then(|segment| segment.to_str())
            .map_or_else(|| display_path.display().to_string(), str::to_owned);
        let checkout_kind = if repo.git_dir() == repo.common_dir() {
            CheckoutKind::Main
        } else {
            CheckoutKind::LinkedWorktree
        };

        let head_short_sha = head_oid.map(|id| id.to_hex_with_len(7).to_string());
        let (branch, is_detached) = match (head_ref_name.as_deref(), head_short_sha.as_deref()) {
            (Some(branch_name), _) => (branch_name.to_owned(), false),
            (None, Some(short_sha)) => (format!("detached@{short_sha}"), true),
            (None, None) => ("unborn".to_owned(), false),
        };

        let recent_commit_count = match (cutoff, head_oid) {
            (Some(cutoff_at), Some(oid)) => {
                Some(Self::count_commits_since(&repo, oid, cutoff_at, cancel)?)
            }
            (Some(_), None) => Some(0),
            (None, _) => None,
        };

        let sync = Self::inspect_sync(&repo, head_ref_name.as_deref(), head_oid, cancel)?;

        Ok(RepoActivityInspectOutcome::Matched(Box::new(
            RepoActivityEntry {
                name,
                path: display_path,
                checkout_kind,
                branch,
                is_detached,
                head_short_sha,
                latest_commit_at,
                latest_commit_subject,
                recent_commit_count,
                sync,
                dirty,
                last_activity_at,
            },
        )))
    }

    fn head_commit_summary(
        repo: &Repository,
        oid: ObjectId,
    ) -> eyre::Result<(Option<DateTime<Utc>>, Option<String>)> {
        let commit = repo.find_commit(oid)?;
        let commit_at = DateTime::<Utc>::from_timestamp(commit.time()?.seconds, 0);
        let subject = commit
            .message_raw()?
            .to_str_lossy()
            .lines()
            .next()
            .map(|line| line.trim().to_owned())
            .filter(|line| !line.is_empty());
        Ok((commit_at, subject))
    }

    fn count_commits_since(
        repo: &Repository,
        head_oid: ObjectId,
        cutoff: DateTime<Utc>,
        cancel: &CancellationScope,
    ) -> eyre::Result<usize> {
        let cutoff_secs = cutoff.timestamp();
        let walk = repo
            .rev_walk([head_oid])
            .sorting(Sorting::ByCommitTime(CommitTimeOrder::NewestFirst))
            .all()?;
        let mut count = 0usize;
        let mut consecutive_older = 0usize;

        for (visited, step) in walk.enumerate() {
            if visited.is_multiple_of(CANCEL_CHECK_INTERVAL) {
                cancel.bail_if_cancelled()?;
            }
            let Ok(info) = step else {
                continue;
            };
            let secs = match info.commit_time {
                Some(time) => time,
                None => match info.object().and_then(|commit| Ok(commit.time()?.seconds)) {
                    Ok(time) => time,
                    Err(_) => continue,
                },
            };
            if secs >= cutoff_secs {
                count += 1;
                consecutive_older = 0;
            } else {
                consecutive_older += 1;
                // Allow a 24-hour skew buffer before stopping once the frontier moves
                // strictly past the cutoff.
                if (secs < cutoff_secs.saturating_sub(86_400) && consecutive_older >= 16)
                    || consecutive_older >= 128
                {
                    break;
                }
            }
        }
        Ok(count)
    }

    fn inspect_sync(
        repo: &Repository,
        branch_name: Option<&str>,
        head_oid: Option<ObjectId>,
        cancel: &CancellationScope,
    ) -> eyre::Result<RepoSyncStatus> {
        let config = repo.config_snapshot();
        let plumbing = config.plumbing();
        let has_remote = plumbing
            .sections_by_name("remote")
            .is_some_and(|mut sections| sections.next().is_some());

        let Some(branch_name) = branch_name else {
            return Ok(RepoSyncStatus {
                has_remote,
                ..RepoSyncStatus::default()
            });
        };

        let Ok(section) = plumbing.section("branch", Some(branch_name.into())) else {
            return Ok(RepoSyncStatus {
                has_remote,
                ..RepoSyncStatus::default()
            });
        };
        let remote = section
            .value("remote")
            .map(|value| value.to_str_lossy().trim().to_owned())
            .filter(|value| !value.is_empty());
        let merge = section
            .value("merge")
            .map(|value| value.to_str_lossy().trim().to_owned())
            .filter(|value| !value.is_empty());
        let (Some(remote), Some(merge)) = (remote, merge) else {
            return Ok(RepoSyncStatus {
                has_remote,
                ..RepoSyncStatus::default()
            });
        };

        let tracking_ref = if remote == "." {
            if merge.starts_with("refs/") {
                merge
            } else {
                format!("refs/heads/{merge}")
            }
        } else {
            let short_merge = merge.strip_prefix("refs/heads/").unwrap_or(&merge);
            format!("refs/remotes/{remote}/{short_merge}")
        };

        let Some(reference) = repo.try_find_reference(tracking_ref.as_str())? else {
            return Ok(RepoSyncStatus {
                has_remote,
                ..RepoSyncStatus::default()
            });
        };
        let Ok(upstream_oid) = reference.into_fully_peeled_id().map(gix::Id::detach) else {
            return Ok(RepoSyncStatus {
                has_remote,
                ..RepoSyncStatus::default()
            });
        };
        let upstream_branch = tracking_ref
            .strip_prefix("refs/remotes/")
            .or_else(|| tracking_ref.strip_prefix("refs/heads/"))
            .unwrap_or(&tracking_ref)
            .to_owned();

        let (ahead, behind) = match head_oid {
            Some(head_oid) if head_oid == upstream_oid => (0, 0),
            Some(head_oid) => (
                Self::count_exclusive_commits(repo, head_oid, upstream_oid, cancel)?,
                Self::count_exclusive_commits(repo, upstream_oid, head_oid, cancel)?,
            ),
            None => (0, 0),
        };

        Ok(RepoSyncStatus {
            has_remote: has_remote || remote == ".",
            has_upstream: true,
            upstream_branch: Some(upstream_branch),
            ahead,
            behind,
        })
    }

    fn count_exclusive_commits(
        repo: &Repository,
        tip: ObjectId,
        hidden: ObjectId,
        cancel: &CancellationScope,
    ) -> eyre::Result<usize> {
        let walk = repo.rev_walk([tip]).with_hidden([hidden]).all()?;
        let mut count = 0usize;
        for step in walk {
            if count.is_multiple_of(CANCEL_CHECK_INTERVAL) {
                cancel.bail_if_cancelled()?;
            }
            if step.is_ok() {
                count += 1;
            }
        }
        Ok(count)
    }

    fn inspect_dirty(
        repo: &Repository,
        cancel: &CancellationScope,
    ) -> eyre::Result<RepoDirtySummary> {
        let workdir = repo.workdir();
        let items = repo
            .status(Discard)?
            .index_worktree_submodules(None)
            .index_worktree_rewrites(None)
            .tree_index_track_renames(TrackRenames::Disabled)
            .untracked_files(UntrackedFiles::Collapsed)
            .into_iter(Vec::new())?;

        let mut staged_count = 0usize;
        let mut unstaged_count = 0usize;
        let mut untracked_count = 0usize;
        let mut dirty_modified_at: Option<DateTime<Utc>> = None;

        for (seen, result) in items.enumerate() {
            if seen.is_multiple_of(CANCEL_CHECK_INTERVAL) {
                cancel.bail_if_cancelled()?;
            }
            match result? {
                Item::TreeIndex(change) => {
                    staged_count += 1;
                    if let Some(root) = workdir
                        && let Ok(rel) = change.location().to_path()
                    {
                        Self::record_mtime(&root.join(rel), &mut dirty_modified_at);
                    }
                }
                Item::IndexWorktree(change) => {
                    let Some(summary) = change.summary() else {
                        continue;
                    };
                    if matches!(summary, Summary::Added) {
                        untracked_count += 1;
                    } else {
                        unstaged_count += 1;
                    }
                    if let Some(root) = workdir
                        && let Ok(rel) = change.rela_path().to_path()
                    {
                        Self::record_mtime(&root.join(rel), &mut dirty_modified_at);
                    }
                }
            }
        }

        let is_dirty = staged_count > 0 || unstaged_count > 0 || untracked_count > 0;
        if is_dirty && dirty_modified_at.is_none() {
            Self::record_mtime(&repo.git_dir().join("index"), &mut dirty_modified_at);
        }

        Ok(RepoDirtySummary {
            staged_count,
            unstaged_count,
            untracked_count,
            is_dirty,
            dirty_modified_at,
        })
    }

    fn record_mtime(path: &Path, newest: &mut Option<DateTime<Utc>>) {
        let Ok(meta) = fs::symlink_metadata(path) else {
            return;
        };
        let Ok(modified) = meta.modified() else {
            return;
        };
        let timestamp: DateTime<Utc> = modified.into();
        *newest = Some(newest.map_or(timestamp, |current| current.max(timestamp)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ActivityWindow;
    use crate::operations::RepoActivityDiscoverySource;
    use gix::Id;
    use gix::ThreadSafeRepository;
    use gix::actor::SignatureRef;
    use gix::create;
    use gix::index::write;
    use gix::objs::tree::EntryKind;
    use gix::refs::transaction::PreviousValue;
    use std::fs::OpenOptions;
    use std::io::Write;
    use teamy_cancellation::CancellationErrorExt;
    use teamy_cancellation::CancellationToken;
    use tempfile::TempDir;

    fn test_open_options() -> open::Options {
        open::Options::isolated().config_overrides([
            "init.defaultBranch=main",
            "core.autocrlf=false",
            "user.name=Fixture",
            "user.email=test@example.invalid",
        ])
    }

    fn init_repo(dir: &Path) -> Repository {
        fs::create_dir_all(dir).unwrap();
        ThreadSafeRepository::init_opts(
            dir,
            create::Kind::WithWorktree,
            create::Options::default(),
            test_open_options(),
        )
        .unwrap()
        .into()
    }

    fn open_repo(dir: &Path) -> Repository {
        ThreadSafeRepository::open_opts(dir, test_open_options())
            .unwrap()
            .into()
    }

    #[expect(
        clippy::default_trait_access,
        reason = "gix does not re-export index::write::SharedPermissions on its stable API"
    )]
    fn write_index(repo: &Repository, tree: &ObjectId) {
        repo.index_from_tree(tree)
            .unwrap()
            .write(write::Options::default(), Default::default())
            .unwrap();
    }

    fn commit_file(
        dir: &Path,
        rel_path: &str,
        contents: &str,
        subject: &str,
        unix_secs: i64,
    ) -> ObjectId {
        let full = dir.join(rel_path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&full, contents).unwrap();
        let repo = open_repo(dir);
        let mut editor = match repo.head_tree() {
            Ok(tree) => tree.edit().unwrap(),
            Err(_) => repo.empty_tree().edit().unwrap(),
        };
        let blob = repo.write_blob(contents.as_bytes()).unwrap();
        editor.upsert(rel_path, EntryKind::Blob, blob).unwrap();
        let tree = editor.write().unwrap().detach();
        write_index(&repo, &tree);
        let parents = repo.head().unwrap().id().map(Id::detach);
        let time_str = format!("{unix_secs} +0000");
        let sig = SignatureRef {
            name: "Fixture".into(),
            email: "test@example.invalid".into(),
            time: time_str.as_str(),
        };
        repo.commit_as(sig, sig, "HEAD", format!("{subject}\n"), tree, parents)
            .unwrap()
            .detach()
    }

    fn stage_file(dir: &Path, rel_path: &str, contents: &str) {
        let full = dir.join(rel_path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&full, contents).unwrap();
        let repo = open_repo(dir);
        let mut editor = repo.head_tree().unwrap().edit().unwrap();
        let blob = repo.write_blob(contents.as_bytes()).unwrap();
        editor.upsert(rel_path, EntryKind::Blob, blob).unwrap();
        let tree = editor.write().unwrap().detach();
        write_index(&repo, &tree);
    }

    fn set_upstream(dir: &Path, branch: &str, remote: &str, target_oid: ObjectId) {
        let repo = open_repo(dir);
        repo.reference(
            format!("refs/remotes/{remote}/{branch}"),
            target_oid,
            PreviousValue::Any,
            "fixture upstream",
        )
        .unwrap();
        let mut config = OpenOptions::new()
            .append(true)
            .open(dir.join(".git/config"))
            .unwrap();
        writeln!(
            config,
            "\n[remote \"{remote}\"]\n\turl = https://example.invalid/org/repo.git\n\tfetch = +refs/heads/*:refs/remotes/{remote}/*\n[branch \"{branch}\"]\n\tremote = {remote}\n\tmerge = refs/heads/{branch}"
        )
        .unwrap();
    }

    fn create_detached_worktree(
        main_dir: &Path,
        worktree_name: &str,
        worktree_dir: &Path,
        commit_oid: ObjectId,
    ) {
        let admin_dir = main_dir.join(".git").join("worktrees").join(worktree_name);
        fs::create_dir_all(&admin_dir).unwrap();
        fs::create_dir_all(worktree_dir).unwrap();
        let wt_git_file = worktree_dir.join(".git");
        fs::write(admin_dir.join("commondir"), "../..\n").unwrap();
        fs::write(admin_dir.join("HEAD"), format!("{commit_oid}\n")).unwrap();
        fs::write(
            admin_dir.join("gitdir"),
            format!("{}\n", wt_git_file.to_string_lossy().replace('\\', "/")),
        )
        .unwrap();
        fs::write(
            &wt_git_file,
            format!(
                "gitdir: {}\n",
                admin_dir.to_string_lossy().replace('\\', "/")
            ),
        )
        .unwrap();
        let wt_repo = open_repo(worktree_dir);
        let tree = wt_repo
            .find_commit(commit_oid)
            .unwrap()
            .tree_id()
            .unwrap()
            .detach();
        write_index(&wt_repo, &tree);
        fs::write(worktree_dir.join("lib.rs"), "v1\n").unwrap();
    }

    fn build_multi_repo_fixture(now: DateTime<Utc>) -> TempDir {
        let temp = TempDir::new().unwrap();
        let old_secs = now.timestamp() - 10 * 86_400;
        let recent_secs = now.timestamp() - 3 * 3_600;

        let old_synced = temp.path().join("old-synced");
        let _ = init_repo(&old_synced);
        let oid_old = commit_file(&old_synced, "README.md", "old\n", "Initial old", old_secs);
        set_upstream(&old_synced, "main", "origin", oid_old);

        let ahead_repo = temp.path().join("ahead-repo");
        let _ = init_repo(&ahead_repo);
        let base_oid = commit_file(&ahead_repo, "lib.rs", "v1\n", "Base commit", old_secs);
        let _ = commit_file(
            &ahead_repo,
            "lib.rs",
            "v2\n",
            "Add feature work",
            recent_secs,
        );
        set_upstream(&ahead_repo, "main", "origin", base_oid);

        let dirty_repo = temp.path().join("dirty-repo");
        let _ = init_repo(&dirty_repo);
        let _ = commit_file(
            &dirty_repo,
            "tracked.txt",
            "original\n",
            "Ancient commit",
            old_secs,
        );
        stage_file(&dirty_repo, "staged.txt", "staged content\n");
        fs::write(dirty_repo.join("tracked.txt"), "edited unstaged\n").unwrap();
        fs::write(dirty_repo.join("scratch.txt"), "untracked file\n").unwrap();

        let worktree_dir = temp.path().join("ahead-worktree");
        create_detached_worktree(&ahead_repo, "ahead-worktree", &worktree_dir, base_oid);

        let noise_repo = temp.path().join("node_modules").join("ignored-pkg");
        let _ = init_repo(&noise_repo);
        let _ = commit_file(&noise_repo, "index.js", "1\n", "Noise", recent_secs);

        temp
    }

    #[test]
    fn inspects_dirty_sync_and_window_sorting_on_real_temp_repos() {
        let now = Utc::now();
        let temp = build_multi_repo_fixture(now);

        CancellationToken::new()
            .with_scope(|cancel| {
                let report = ReposActivityOperation::execute_at(
                    &ReposActivityRequest {
                        window: Some(ActivityWindow::parse("48h").unwrap()),
                        roots: vec![temp.path().to_path_buf()],
                        ..ReposActivityRequest::default()
                    },
                    now,
                    &cancel,
                )?;
                assert_eq!(
                    report.discovery_source,
                    RepoActivityDiscoverySource::ExplicitRoots
                );
                assert_eq!(report.discovered_count, 4);
                assert_eq!(report.inspected_count, 4);
                let names: Vec<&str> = report
                    .repositories
                    .iter()
                    .map(|repo| repo.name.as_str())
                    .collect();
                assert_eq!(names, vec!["dirty-repo", "ahead-repo"]);

                let dirty = &report.repositories[0];
                assert!(dirty.dirty.is_dirty);
                assert_eq!(dirty.dirty.staged_count, 1);
                assert_eq!(dirty.dirty.unstaged_count, 1);
                assert_eq!(dirty.dirty.untracked_count, 1);
                assert!(dirty.dirty.dirty_modified_at.is_some());
                assert!(dirty.last_activity_at > dirty.latest_commit_at);
                assert_eq!(dirty.recent_commit_count, Some(0));
                assert!(!dirty.sync.has_remote);
                assert!(!dirty.sync.has_upstream);
                assert!(dirty.sync.is_unpushed());

                let ahead = &report.repositories[1];
                assert!(!ahead.dirty.is_dirty);
                assert!(ahead.sync.has_upstream);
                assert_eq!(ahead.sync.upstream_branch.as_deref(), Some("origin/main"));
                assert_eq!(ahead.sync.ahead, 1);
                assert_eq!(ahead.sync.behind, 0);
                assert_eq!(ahead.recent_commit_count, Some(1));
                assert_eq!(
                    ahead.latest_commit_subject.as_deref(),
                    Some("Add feature work")
                );
                assert_eq!(ahead.checkout_kind, CheckoutKind::Main);
                eyre::Ok(())
            })
            .unwrap();
    }

    #[test]
    fn filters_dirty_unpushed_worktrees_and_limits_results() {
        let now = Utc::now();
        let temp = build_multi_repo_fixture(now);

        CancellationToken::new()
            .with_scope(|cancel| {
                let dirty_only = ReposActivityOperation::execute_at(
                    &ReposActivityRequest {
                        window: None,
                        dirty_only: true,
                        roots: vec![temp.path().to_path_buf()],
                        ..ReposActivityRequest::default()
                    },
                    now,
                    &cancel,
                )?;
                assert_eq!(dirty_only.repositories.len(), 1);
                assert_eq!(dirty_only.repositories[0].name, "dirty-repo");

                let unpushed = ReposActivityOperation::execute_at(
                    &ReposActivityRequest {
                        window: None,
                        unpushed_only: true,
                        roots: vec![temp.path().to_path_buf()],
                        ..ReposActivityRequest::default()
                    },
                    now,
                    &cancel,
                )?;
                let unpushed_names: Vec<&str> = unpushed
                    .repositories
                    .iter()
                    .map(|repo| repo.name.as_str())
                    .collect();
                assert_eq!(
                    unpushed_names,
                    vec!["dirty-repo", "ahead-repo", "ahead-worktree"]
                );
                let wt = &unpushed.repositories[2];
                assert_eq!(wt.checkout_kind, CheckoutKind::LinkedWorktree);
                assert!(wt.is_detached);
                assert!(wt.branch.starts_with("detached@"));

                let limited = ReposActivityOperation::execute_at(
                    &ReposActivityRequest {
                        window: None,
                        limit: Some(2),
                        roots: vec![temp.path().to_path_buf()],
                        ..ReposActivityRequest::default()
                    },
                    now,
                    &cancel,
                )?;
                assert_eq!(limited.total_matching, 4);
                assert_eq!(limited.repositories.len(), 2);
                eyre::Ok(())
            })
            .unwrap();
    }

    #[test]
    fn reports_behind_upstream_count_accurately() {
        let temp = TempDir::new().unwrap();
        let now = Utc::now();
        let repo_dir = temp.path().join("behind-repo");
        let _ = init_repo(&repo_dir);
        let c1 = commit_file(&repo_dir, "a.txt", "1\n", "First", now.timestamp() - 7200);
        let c2 = commit_file(&repo_dir, "a.txt", "2\n", "Second", now.timestamp() - 3600);
        // Move local HEAD back to c1 while upstream sits at c2.
        let repo = open_repo(&repo_dir);
        repo.reference("refs/heads/main", c1, PreviousValue::Any, "reset to c1")
            .unwrap();
        let tree = repo.find_commit(c1).unwrap().tree_id().unwrap().detach();
        write_index(&repo, &tree);
        fs::write(repo_dir.join("a.txt"), "1\n").unwrap();
        set_upstream(&repo_dir, "main", "origin", c2);

        CancellationToken::new()
            .with_scope(|cancel| {
                let entry = ReposActivityOperation::inspect_repository(&repo_dir, None, &cancel)?
                    .expect("non-bare checkout");
                assert!(entry.sync.has_upstream);
                assert_eq!(entry.sync.ahead, 0);
                assert_eq!(entry.sync.behind, 1);
                assert!(!entry.sync.is_unpushed());
                assert_eq!(entry.sync.summary_label(), "↓1 behind");
                eyre::Ok(())
            })
            .unwrap();
    }

    #[test]
    fn inspect_repository_is_strictly_read_only_and_preserves_workdir_mtime() {
        let temp = TempDir::new().unwrap();
        let repo_dir = temp.path().join("readonly-repo");
        let _ = init_repo(&repo_dir);
        let _ = commit_file(&repo_dir, "a.txt", "hello\n", "Init", 1_700_000_000);

        let before_mtime = fs::metadata(&repo_dir).unwrap().modified().unwrap();
        thread::sleep(Duration::from_millis(50));

        CancellationToken::new()
            .with_scope(|cancel| {
                let entry = ReposActivityOperation::inspect_repository(&repo_dir, None, &cancel)?
                    .expect("non-bare checkout");
                assert!(!entry.dirty.is_dirty);
                eyre::Ok(())
            })
            .unwrap();

        let after_mtime = fs::metadata(&repo_dir).unwrap().modified().unwrap();
        assert_eq!(
            after_mtime, before_mtime,
            "read-only inspection must never create probe files or alter worktree directory mtime"
        );
    }

    #[test]
    fn respects_cancellation_during_execution() {
        let temp = TempDir::new().unwrap();
        let repo_dir = temp.path().join("cancelled-repo");
        let _ = init_repo(&repo_dir);
        let _ = commit_file(&repo_dir, "a.txt", "1\n", "Init", Utc::now().timestamp());

        let token = CancellationToken::new();
        token.request_cancel("stop test scan");
        let error = token
            .with_scope(|cancel| {
                ReposActivityOperation::execute(
                    &ReposActivityRequest {
                        window: None,
                        roots: vec![temp.path().to_path_buf()],
                        ..ReposActivityRequest::default()
                    },
                    &cancel,
                )
            })
            .unwrap_err();
        assert_eq!(
            error
                .as_cancellation()
                .expect("cancellation error must remain typed")
                .reason,
            "stop test scan"
        );
    }
}
