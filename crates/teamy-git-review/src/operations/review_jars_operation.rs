use super::ReviewFoldersOperation;
use super::ReviewJarsRequest;
use super::ReviewOpenReport;
use super::ReviewPairsOperation;
use super::prepared_review::PreparedReview;
use super::prepared_review::SnapshotSource;
use super::snapshot_pack::SnapshotPack;
use crate::domain::JarPair;
use crate::domain::RepoRelativePath;
use crate::store::SessionStore;
use eyre::Result;
use eyre::WrapErr;
use eyre::ensure;
use gix::objs::tree::EntryKind;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;
use teamy_cancellation::CancellationScope;
use teamy_cancellation::CancellationToken;
use teamy_git_jar::JarChange;
use teamy_git_jar::JarCounts;
use teamy_git_jar::JarKind;
use teamy_git_jar::compare_jars;
use teamy_git_jar::read_jar;

/// Publishing is the last checkpoint. Callers can close cancellation
/// there, before the final scope check and the first saved session write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JarStage {
    Base,
    Head,
    Entries,
    Snapshot,
    Publishing,
}

#[derive(Debug)]
pub struct ReviewJarsOperation;

impl ReviewJarsOperation {
    /// Snapshot two regular files and their changed entries. Archive
    /// names address bare Git trees only, never host filesystem paths.
    /// # Errors
    /// Rejects unreadable or unsupported inputs and failed snapshots.
    pub fn execute(store: &SessionStore, request: ReviewJarsRequest) -> Result<ReviewOpenReport> {
        CancellationToken::new()
            .with_scope(|scope| Self::execute_with_scope(store, request, &scope))
    }

    /// # Errors
    /// Returns archive, comparison, cancellation or persistence errors.
    pub fn execute_with_scope(
        store: &SessionStore,
        request: ReviewJarsRequest,
        cancel: &CancellationScope,
    ) -> Result<ReviewOpenReport> {
        Self::execute_with_progress(store, request, cancel, |_| {})
    }

    /// Report stage changes without requiring an observer for each entry.
    /// # Errors
    /// Returns archive, comparison, cancellation or persistence errors.
    pub fn execute_with_progress(
        store: &SessionStore,
        request: ReviewJarsRequest,
        cancel: &CancellationScope,
        mut notify: impl FnMut(JarStage),
    ) -> Result<ReviewOpenReport> {
        cancel.bail_if_cancelled()?;
        let mut request = request;
        if let Some(key) = request.pair.as_deref() {
            let report = ReviewPairsOperation::jars(&request.base, &request.head)?;
            (request.base, request.head) = report.jar_inputs(key)?;
        } else {
            ensure!(
                ![&request.base, &request.head]
                    .iter()
                    .any(|path| path.to_string_lossy().contains('*')),
                "Choose a matching folder with --pair or compare multiple JARs with review batch --all-jars."
            );
        }
        let inputs = JarInputs::read(store, request, cancel, &mut notify)?;
        let prepared = inputs.stage(cancel, &mut notify)?;
        notify(JarStage::Publishing);
        cancel.bail_if_cancelled()?;
        prepared.publish(store)
    }
}
/// Keep one bounded copy of each input across the reuse check and staging.
/// A rebuild during review cannot substitute bytes between those steps.
#[derive(Debug)]
pub(super) struct JarInputs {
    pub request: ReviewJarsRequest,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
    root: PathBuf,
}

impl JarInputs {
    #[tracing::instrument(name = "read_jar_inputs", level = "info", skip_all)]
    pub fn read(
        store: &SessionStore,
        mut request: ReviewJarsRequest,
        cancel: &CancellationScope,
        mut notify: impl FnMut(JarStage),
    ) -> Result<Self> {
        let mut stage = |step| {
            notify(step);
            cancel.bail_if_cancelled()
        };
        stage(JarStage::Base)?;
        let started = Instant::now();
        let base = Self::input(&request.base)?;
        let head = Self::input(&request.head)?;
        let root = ReviewFoldersOperation::snapshot_root(store, &base, &head)?;
        let before = read_jar(&base, cancel).wrap_err("Read base JAR")?;
        stage(JarStage::Head)?;
        let after = read_jar(&head, cancel).wrap_err("Read head JAR")?;
        tracing::debug!(read_ms = started.elapsed().as_millis(), "Read both JARs");
        request.base = base;
        request.head = head;
        Ok(Self {
            request,
            before,
            after,
            root,
        })
    }

    #[tracing::instrument(name = "stage_jar_review", level = "info", skip_all)]
    pub fn stage(
        self,
        cancel: &CancellationScope,
        mut notify: impl FnMut(JarStage),
    ) -> Result<PreparedReview> {
        let started = Instant::now();
        let Self {
            request,
            before,
            after,
            root,
        } = self;
        notify(JarStage::Entries);
        cancel.bail_if_cancelled()?;
        let (snapshot, repo) = SnapshotPack::create(&root)?;
        let mut pack = SnapshotPack::new(&repo);
        let mut left = repo.empty_tree().edit()?;
        let mut right = repo.empty_tree().edit()?;
        let mut counts = JarCounts::default();
        let mut initial = None;
        let inventory = compare_jars(&before, &after, cancel, |entry| {
            let path = RepoRelativePath::parse(entry.path)?;
            let kind = JarChange::classify(&entry).kind;
            counts.record(kind);
            let priority = match kind {
                JarKind::Bytecode => 0,
                JarKind::Signature => 1,
                JarKind::Unclassified => 2,
                JarKind::Resource => 3,
                JarKind::ClassAdded | JarKind::ClassRemoved => 4,
                JarKind::LineNumbersOnly => 5,
                JarKind::ArchiveMetadata | JarKind::Unchanged => 6,
            };
            if initial.as_ref().is_none_or(|(best, _)| priority < *best) {
                initial = Some((priority, path.clone()));
            }
            if let Some(bytes) = entry.base {
                left.upsert(path.as_str(), EntryKind::Blob, pack.add(bytes)?)?;
            }
            if let Some(bytes) = entry.head {
                right.upsert(path.as_str(), EntryKind::Blob, pack.add(bytes)?)?;
            }
            Ok(())
        })?;
        drop((before, after));
        notify(JarStage::Snapshot);
        cancel.bail_if_cancelled()?;
        let trees = (left.write()?.detach(), right.write()?.detach());
        let open = pack.finish("JAR", trees, request.session_id, request.view_id)?;
        let pair = JarPair {
            base: request
                .base
                .to_str()
                .ok_or_else(|| eyre::eyre!("Base JAR path is not UTF-8"))?
                .into(),
            head: request
                .head
                .to_str()
                .ok_or_else(|| eyre::eyre!("Head JAR path is not UTF-8"))?
                .into(),
            target: request.pair,
            inventory,
            counts,
            initial_path: initial.map(|(_, path)| path),
        };
        tracing::debug!(
            changed = pair.counts.total(),
            total_ms = started.elapsed().as_millis(),
            "Staged JAR comparison"
        );
        Ok(PreparedReview {
            snapshot,
            source: SnapshotSource::Jars(Box::new(pair)),
            request: open,
        })
    }

    fn input(path: &Path) -> Result<PathBuf> {
        ensure!(!path.as_os_str().is_empty(), "Choose both JAR files");
        let path = path
            .canonicalize()
            .wrap_err_with(|| format!("Cannot open {}", path.display()))?;
        ensure!(
            path.is_file(),
            "Expected a regular JAR at {}",
            path.display()
        );
        Ok(path)
    }
}
