use super::ReviewFoldersRequest;
use super::ReviewOpenOperation;
use super::ReviewOpenReport;
use super::ReviewOpenRequest;
use super::snapshot_pack::SnapshotPack;
use super::snapshot_path::Input;
use super::snapshot_path::SnapshotPath;
use crate::domain::FolderPair;
use crate::domain::GitObjectId;
use crate::domain::RepoRelativePath;
use crate::store::SessionStore;
use eyre::WrapErr;
use gix::ObjectId;
use gix::Repository;
use gix::ThreadSafeRepository;
use gix::actor::SignatureRef;
use gix::create;
use gix::objs::tree::EntryKind;
use gix::open;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::path::absolute;
use std::time::Instant;
use tempfile::Builder;

#[derive(Debug)]
pub struct ReviewFoldersOperation;

type Entries = BTreeMap<RepoRelativePath, Input>;

impl ReviewFoldersOperation {
    /// Pin the observed differences without adding anything to either source tree.
    /// A later open reads only the changed blobs in the private snapshot.
    ///
    /// # Errors
    /// Returns directory, content, snapshot creation and session errors.
    pub fn execute(
        store: &SessionStore,
        request: ReviewFoldersRequest,
    ) -> eyre::Result<ReviewOpenReport> {
        let started = Instant::now();
        let base = Self::directory(&request.base)?;
        let head = Self::directory(&request.head)?;
        // Resolve the nearest ancestor even on a first run. Creating the
        // application home before this check could modify an input folder.
        let root = absolute(store.app_home().join("snapshots"))?;
        for ancestor in root.ancestors() {
            if ancestor.try_exists()? {
                let existing = ancestor.canonicalize()?;
                eyre::ensure!(
                    !existing.starts_with(&base) && !existing.starts_with(&head),
                    "Choose source folders that do not contain the Teamy Git application home"
                );
                break;
            }
        }
        let pair = FolderPair {
            base: Self::name(&base)?.into(),
            head: Self::name(&head)?.into(),
        };
        fs::create_dir_all(&root)?;
        let snapshot = Builder::new().prefix("comparison-").tempdir_in(root)?;
        let repo: Repository = ThreadSafeRepository::init_opts(
            snapshot.path(),
            create::Kind::Bare,
            create::Options::default(),
            open::Options::isolated(),
        )?
        .into();
        let repo = repo.with_object_memory();
        let mut pack = SnapshotPack::new(&repo);
        let listing = Instant::now();
        let base_entries = Self::entries(&base)?;
        let head_entries = Self::entries(&head)?;
        let entries = base_entries.len() + head_entries.len();
        let listing_ms = listing.elapsed().as_millis();
        let comparing = Instant::now();
        let (base_tree, head_tree) = Self::trees(&repo, &mut pack, base_entries, head_entries)?;
        let comparing_ms = comparing.elapsed().as_millis();
        let packing = Instant::now();
        // Deterministic identities describe source bytes, not the current user's
        // Git identity or clock. The session records when the review was opened.
        let actor = SignatureRef {
            name: "Teamy Git".into(),
            email: "snapshot@localhost".into(),
            time: "0 +0000",
        };
        let base = repo.commit_as(
            actor,
            actor,
            "HEAD",
            "Folder base",
            base_tree,
            [] as [ObjectId; 0],
        )?;
        let head = repo.commit_as(actor, actor, "HEAD", "Folder head", head_tree, [base])?;
        pack.flush()?;
        let packing_ms = packing.elapsed().as_millis();
        let opening = Instant::now();
        let request = ReviewOpenRequest {
            repo_path: snapshot.path().to_owned(),
            base: GitObjectId::parse(base.to_string())?,
            head: GitObjectId::parse(head.to_string())?,
            merge_base: None,
            remote_url: None,
            pr_number: None,
            session_id: request.session_id,
            view_id: request.view_id,
        };
        let result = ReviewOpenOperation::open(store, request, Some(pair))?;
        let _saved_path = snapshot.keep();
        tracing::debug!(
            entries,
            changed = result.file_count,
            listing_ms,
            comparing_ms,
            packing_ms,
            opening_ms = opening.elapsed().as_millis(),
            total_ms = started.elapsed().as_millis(),
            "Pinned folder comparison"
        );
        Ok(result)
    }

    fn directory(root: &Path) -> eyre::Result<PathBuf> {
        eyre::ensure!(
            !root.as_os_str().is_empty(),
            "Choose both folders to compare"
        );
        let root = root
            .canonicalize()
            .wrap_err_with(|| format!("Cannot open {}", root.display()))?;
        eyre::ensure!(root.is_dir(), "Expected a folder at {}", root.display());
        Ok(root)
    }

    fn name(path: &Path) -> eyre::Result<&str> {
        path.to_str()
            .ok_or_else(|| eyre::eyre!("Path is not UTF-8: {}", path.display()))
    }

    fn entries(root: &Path) -> eyre::Result<Entries> {
        let mut result = Entries::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in
                fs::read_dir(&dir).wrap_err_with(|| format!("Cannot list {}", dir.display()))?
            {
                let entry = entry?;
                let path = entry.path();
                if entry.file_name().eq_ignore_ascii_case(".git") {
                    continue;
                }
                let ty = entry.file_type()?;
                let kind = if Self::is_link(&entry, ty)? {
                    EntryKind::Link
                } else if ty.is_dir() {
                    pending.push(path);
                    continue;
                } else if ty.is_file() {
                    #[cfg(unix)]
                    let kind = Self::file_kind(&entry)?;
                    #[cfg(not(unix))]
                    let kind = EntryKind::Blob;
                    kind
                } else {
                    eyre::bail!("Cannot compare special file {}", path.display());
                };
                let relative = Self::name(path.strip_prefix(root)?)?;
                #[cfg(windows)]
                let relative = relative.replace('\\', "/");
                result.insert(RepoRelativePath::parse(relative)?, (path, kind));
            }
        }
        Ok(result)
    }

    pub(super) fn is_link(entry: &fs::DirEntry, ty: fs::FileType) -> eyre::Result<bool> {
        // Directory junctions also redirect traversal on Windows. Treat them
        // as links, including junctions back into an ancestor of this folder.
        #[cfg(windows)]
        if ty.is_dir() {
            use std::os::windows::fs::MetadataExt;
            use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            return Ok(entry.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0);
        }
        #[cfg(not(windows))]
        let _ = entry;
        Ok(ty.is_symlink())
    }

    #[cfg(unix)]
    fn file_kind(entry: &fs::DirEntry) -> eyre::Result<EntryKind> {
        use std::os::unix::fs::PermissionsExt;
        Ok(if entry.metadata()?.permissions().mode() & 0o111 != 0 {
            EntryKind::BlobExecutable
        } else {
            EntryKind::Blob
        })
    }

    fn trees(
        repo: &Repository,
        blobs: &mut SnapshotPack<'_>,
        base: Entries,
        mut head: Entries,
    ) -> eyre::Result<(ObjectId, ObjectId)> {
        let mut old = repo.empty_tree().edit()?;
        let mut new = repo.empty_tree().edit()?;
        let mut paths = Vec::with_capacity(base.len().max(head.len()));
        for (relative, input) in base {
            let after = head.remove(&relative);
            paths.push(SnapshotPath {
                relative,
                base: Some(input),
                head: after,
            });
        }
        paths.extend(head.into_iter().map(|(relative, input)| SnapshotPath {
            relative,
            base: None,
            head: Some(input),
        }));
        SnapshotPath::visit(&paths, |relative, before, after| {
            if before == after {
                return Ok(());
            }
            if let Some((kind, bytes)) = after {
                new.upsert(relative.as_str(), kind, blobs.add(&bytes)?)?;
            }
            if let Some((kind, bytes)) = before {
                old.upsert(relative.as_str(), kind, blobs.add(&bytes)?)?;
            }
            Ok(())
        })?;
        Ok((old.write()?.detach(), new.write()?.detach()))
    }
}
