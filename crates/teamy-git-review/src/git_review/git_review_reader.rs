use super::BlobPair;
use super::ChangeContent;
use super::FileHunkSummary;
use super::GitReviewError as Error;
use super::LoadedBlobContent;
use crate::domain::BlobId;
use crate::domain::ChangedFile;
use crate::domain::ComparisonIdentity;
use crate::domain::DiffSide;
use crate::domain::EolMode;
use crate::domain::FileChangeKind;
use crate::domain::GitFileMode;
use crate::domain::GitObjectId;
use crate::domain::JarPair;
use crate::domain::NonAnchorableReason;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewSource;
use gix::ObjectId;
use gix::Repository;
use gix::Tree;
use gix::bstr::BStr;
use gix::bstr::ByteSlice;
use gix::diff;
use gix::diff::blob::pipeline::Mode;
use gix::diff::blob::pipeline::WorktreeRoots;
use gix::diff::tree::State;
use gix::diff::tree_with_rewrites::Change;
use gix::discover::upwards::Options;
use gix::index;
use gix::objs::Kind;
use gix::objs::TreeRefIter;
use gix::objs::tree::EntryKind;
use gix::objs::tree::EntryMode;
use gix::open;
use gix::worktree::stack::state::attributes::Source;
use std::ops::ControlFlow;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use teamy_git_jar::EntryChange;
use teamy_git_jar::JarChange;

#[derive(Clone, Debug)]
pub struct GitReviewReader {
    repo_path: PathBuf,
    repo: Repository,
    jars: Option<Arc<JarPair>>,
}

impl GitReviewReader {
    /// # Errors
    /// Fails if the path does not lead to a readable repository.
    pub fn open(repo_path: &Path) -> Result<Self, Error> {
        Self::open_local(repo_path, true)
    }

    /// Open an immutable session using the same name-matching policy
    /// that was used to enumerate its entries. Never discover a parent
    /// repository when a private snapshot is missing.
    /// # Errors
    /// Fails if the source repository cannot be read.
    pub fn open_source(source: &ReviewSource) -> Result<Self, Error> {
        let path = Path::new(&source.repo_path);
        let reader = if source.changed_paths_only() {
            Self::open_root(path)?
        } else {
            Self::open(path)?
        };
        Ok(reader.for_jars(source.jars.as_deref()))
    }

    pub(crate) fn for_jars(mut self, jars: Option<&JarPair>) -> Self {
        self.jars = jars.cloned().map(Arc::new);
        self
    }

    #[must_use]
    pub fn jars(&self) -> Option<&JarPair> {
        self.jars.as_deref()
    }

    #[must_use]
    pub fn is_class(&self, path: &RepoRelativePath) -> bool {
        self.jars.is_some() && path.as_str().strip_suffix(".class").is_some()
    }

    pub(crate) fn is_metadata(&self, path: &RepoRelativePath) -> bool {
        self.jars()
            .and_then(|jars| jars.inventory.metadata_path.as_deref())
            == Some(path.as_str())
    }

    pub(crate) fn open_root(repo_path: &Path) -> Result<Self, Error> {
        Self::open_local(repo_path, false)
    }

    fn open_local(repo_path: &Path, discover: bool) -> Result<Self, Error> {
        let missing = |detail| Error::RepositoryNotFound {
            path: repo_path.display().to_string(),
            detail,
        };
        let options = open::Options::isolated().config_overrides([
            "core.useReplaceRefs=false",
            "gitoxide.objects.noReplace=true",
        ]);
        let mut repo = if discover {
            gix::discover_opts(repo_path, Options::default(), options)
                .map_err(|e| missing(e.to_string()))?
        } else {
            gix::open_opts(repo_path, options).map_err(|e| missing(e.to_string()))?
        };
        // Reuse decompressed objects between tree, line and content reads.
        repo.object_cache_size_if_unset(8 * 1024 * 1024);
        let repo_path = repo
            .workdir()
            .unwrap_or_else(|| repo.git_dir())
            .canonicalize()
            .map_err(|e| missing(e.to_string()))?;
        Ok(Self {
            repo_path,
            repo,
            jars: None,
        })
    }

    #[must_use]
    pub fn repo_path(&self) -> &Path {
        &self.repo_path
    }

    #[must_use]
    pub fn git_dir(&self) -> &Path {
        self.repo.git_dir()
    }

    pub(crate) const fn repository(&self) -> &Repository {
        &self.repo
    }

    /// Resolve local commit expressions, including annotated tags, without
    /// consulting a checkout path or changing a ref.
    ///
    /// # Errors
    /// Fails on missing, ambiguous and non-commit revisions.
    pub fn resolve_revision(&self, spec: &str) -> Result<GitObjectId, Error> {
        let spec = spec.trim();
        if spec.is_empty() || spec.contains([':', '\0', '\n', '\r']) {
            return Err(Error::invalid("expected a branch, tag or commit"));
        }
        let commit = self
            .repo
            .rev_parse_single(spec)
            .and_then(|id| id.object())
            .and_then(gix::Object::peel_to_commit)
            .map_err(|error| {
                Error::invalid(format!("cannot resolve '{spec}' to a commit: {error}"))
            })?;
        GitObjectId::parse(commit.id.to_string()).map_err(|e| Error::invalid(e.to_string()))
    }

    fn missing(&self, oid: &str) -> Error {
        Error::MissingGitObject {
            oid: oid.to_owned(),
            repo_path: self.repo_path.display().to_string(),
        }
    }

    fn object(&self, oid: &str) -> Result<gix::Object<'_>, Error> {
        let id = ObjectId::from_hex(oid.as_bytes()).map_err(|e| Error::invalid(e.to_string()))?;
        if id.kind() != self.repo.object_hash() {
            return Err(self.missing(oid));
        }
        self.repo
            .try_find_object(id)
            .map_err(Error::read("read Git object"))?
            .ok_or_else(|| self.missing(oid))
    }

    fn commit(&self, oid: &GitObjectId) -> Result<gix::Commit<'_>, Error> {
        self.object(oid.as_str())?
            .try_into_commit()
            .map_err(Error::read("read commit"))
    }

    /// # Errors
    /// Reports a missing object or an object of the wrong type.
    pub fn verify_commit(&self, oid: &GitObjectId) -> Result<(), Error> {
        self.commit(oid)?;
        Ok(())
    }

    /// # Errors
    /// Fails for unavailable commits or a missing common ancestor.
    pub fn resolve_comparison(
        &self,
        base: GitObjectId,
        merge_base: Option<GitObjectId>,
        head: GitObjectId,
    ) -> Result<ComparisonIdentity, Error> {
        let base_id = self.commit(&base)?.id;
        let head_id = self.commit(&head)?.id;
        let merge_base = if let Some(id) = merge_base {
            self.verify_commit(&id)?;
            id
        } else {
            let common = self
                .repo
                .merge_base(base_id, head_id)
                .map_err(Error::read("find merge base"))?
                .ok_or_else(|| Error::invalid("commits have no common ancestor"))?;
            GitObjectId::parse(common.to_string()).map_err(|e| Error::invalid(e.to_string()))?
        };
        Ok(ComparisonIdentity {
            base,
            merge_base,
            head,
        })
    }

    pub(super) fn tree(&self, oid: &GitObjectId) -> Result<Tree<'_>, Error> {
        self.commit(oid)?
            .tree()
            .map_err(Error::read("read commit tree"))
    }

    #[tracing::instrument(name = "diff_trees", level = "info", skip_all)]
    fn changes(&self, comparison: &ComparisonIdentity) -> Result<Vec<Change>, Error> {
        let base = self.tree(&comparison.merge_base)?;
        let head = self.tree(&comparison.head)?;
        let hash = self.repo.object_hash();
        // A committed comparison must work even while the user's index is
        // missing, being rewritten or corrupt. Feed the rename engine only
        // object IDs. Never use checkout filters, textconv or worktree bytes.
        let attributes = self
            .repo
            .attributes_only(&index::State::new(hash), Source::IdMapping)
            .map_err(Error::read("prepare diff attributes"))?;
        let mut cache = diff::resource_cache(
            &self.repo,
            Mode::ToGit,
            attributes.detach(),
            WorktreeRoots::default(),
        )
        .map_err(Error::read("prepare tree comparison"))?;
        let mut changes = Vec::new();
        diff::tree_with_rewrites(
            TreeRefIter::from_bytes(&base.data, hash),
            TreeRefIter::from_bytes(&head.data, hash),
            &mut cache,
            &mut State::default(),
            &self.repo.objects,
            |change| -> gix::Result<_> {
                if !change.entry_mode().is_tree() {
                    changes.push(change.into_owned());
                }
                Ok(ControlFlow::Continue(()))
            },
            diff::Options::default()
                .with_rewrites(self.jars.is_none().then(diff::Rewrites::default))
                .into(),
        )
        .map_err(|e| Error::ReadFailed {
            operation: "compare trees",
            detail: e.to_string(),
        })?;
        Ok(changes)
    }

    fn path(name: &BStr) -> Result<RepoRelativePath, Error> {
        let raw = name
            .to_str()
            .map_err(|e| Error::invalid(format!("Git path is not UTF-8: {e}")))?;
        RepoRelativePath::parse(raw).map_err(|e| Error::invalid(e.to_string()))
    }

    fn entry(change: &Change) -> Result<ChangedFile, Error> {
        let path = Self::path(change.location())?;
        let (old_mode, old_id) = change.source_entry_mode_and_id();
        let (new_mode, new_id) = change.entry_mode_and_id();
        let change_kind = match change {
            Change::Addition { .. } => FileChangeKind::Added,
            Change::Deletion { .. } => FileChangeKind::Deleted,
            Change::Modification { .. } => FileChangeKind::Modified,
            Change::Rewrite { .. } => FileChangeKind::Renamed,
        };
        let old_path = (change_kind == FileChangeKind::Renamed)
            .then(|| Self::path(change.source_location()))
            .transpose()?;
        let mode = |kind| match kind {
            EntryKind::Blob => Ok(GitFileMode::Regular),
            EntryKind::BlobExecutable => Ok(GitFileMode::Executable),
            EntryKind::Link => Ok(GitFileMode::Symlink),
            EntryKind::Commit => Ok(GitFileMode::Submodule),
            EntryKind::Tree => Err(Error::invalid("unexpected directory in file changes")),
        };
        let base_mode = (change_kind != FileChangeKind::Added)
            .then(|| mode(old_mode.kind()))
            .transpose()?;
        let head_mode = (change_kind != FileChangeKind::Deleted)
            .then(|| mode(new_mode.kind()))
            .transpose()?;
        let blob = |id: &gix::oid| {
            BlobId::parse(id.to_string()).map_err(|e| Error::invalid(e.to_string()))
        };
        Ok(ChangedFile {
            path,
            old_path,
            change_kind,
            base_mode,
            head_mode,
            base_blob_id: base_mode.is_some().then(|| blob(old_id)).transpose()?,
            head_blob_id: head_mode.is_some().then(|| blob(new_id)).transpose()?,
            added_lines: Vec::new(),
            deletions: Vec::new(),
        })
    }

    /// Resolve Git path components byte-for-byte. Stop at a symlink or
    /// gitlink instead of reading arbitrary blob data or a submodule commit
    /// as the next tree.
    pub(super) fn path_entry(
        &self,
        commit: &GitObjectId,
        path: &RepoRelativePath,
    ) -> Result<Option<(EntryMode, ObjectId)>, Error> {
        let mut tree = self.tree(commit)?;
        let mut parts = path.as_str().split('/').peekable();
        while let Some(part) = parts.next() {
            let Some(entry) = tree.find_entry(part) else {
                return Ok(None);
            };
            let mode = entry.mode();
            let id = entry.object_id();
            if parts.peek().is_none() {
                return Ok(Some((mode, id)));
            }
            if !mode.is_tree() {
                return Ok(None);
            }
            tree = self
                .repo
                .find_tree(id)
                .map_err(Error::read("read path tree"))?;
        }
        Ok(None)
    }

    /// Resolve a regular file inside one exact commit. Links in a document
    /// must never cause a checkout read, symlink traversal or submodule access.
    pub(crate) fn pinned_text(
        &self,
        commit: &GitObjectId,
        path: &RepoRelativePath,
        max_bytes: u64,
    ) -> Result<Option<(BlobId, String)>, Error> {
        let Some((blob_id, size)) = self.pinned_blob(commit, path)? else {
            return Ok(None);
        };
        if size > max_bytes {
            return Err(Error::invalid(format!(
                "file exceeds the {max_bytes} byte preview limit"
            )));
        }
        let text = self.read_text(&blob_id)?;
        Ok(Some((blob_id, text)))
    }

    /// Check the entry type and uncompressed size before reading a target.
    pub(crate) fn pinned_blob(
        &self,
        commit: &GitObjectId,
        path: &RepoRelativePath,
    ) -> Result<Option<(BlobId, u64)>, Error> {
        let Some((mode, id)) = self.path_entry(commit, path)? else {
            return Ok(None);
        };
        if !mode.is_blob() {
            return Err(Error::invalid(
                "preview needs a regular file, not a directory, symlink or submodule",
            ));
        }
        self.measure_blob(id).map(Some)
    }

    /// Inspect the uncompressed size before allocating the blob's contents.
    /// Used for regular files from a pinned tree traversal.
    pub(crate) fn listed_blob(&self, id: &GitObjectId) -> Result<(BlobId, u64), Error> {
        let id = ObjectId::from_hex(id.as_str().as_bytes())
            .map_err(|e| Error::invalid(e.to_string()))?;
        self.measure_blob(id)
    }

    fn measure_blob(&self, id: ObjectId) -> Result<(BlobId, u64), Error> {
        let header = self
            .repo
            .find_header(id)
            .map_err(Error::read("read blob size"))?;
        if header.kind() != Kind::Blob {
            return Err(Error::invalid("file entry does not reference a blob"));
        }
        let blob_id = BlobId::parse(id.to_string()).map_err(|e| Error::invalid(e.to_string()))?;
        Ok((blob_id, header.size()))
    }

    pub(crate) fn read_text(&self, blob_id: &BlobId) -> Result<String, Error> {
        let bytes = self.read_blob_bytes(blob_id)?;
        if bytes.contains(&0) {
            return Err(Error::invalid("cannot preview a binary file"));
        }
        String::from_utf8(bytes).map_err(|error| {
            Error::invalid(format!(
                "preview requires UTF-8 text ({})",
                error.utf8_error()
            ))
        })
    }

    /// Rewrites are global. A change to an existing non-directory entry
    /// stays a modification, but either missing side can be a rename.
    pub(crate) fn changed_entry(
        &self,
        comparison: &ComparisonIdentity,
        path: &RepoRelativePath,
    ) -> Result<Option<ChangedFile>, Error> {
        self.changed_entry_on(comparison, path, DiffSide::Head)
    }

    /// Match the path as spelled in the requested tree. Missing sides are
    /// returned too so a caller can distinguish deletions from unchanged files.
    pub(crate) fn changed_entry_on(
        &self,
        comparison: &ComparisonIdentity,
        path: &RepoRelativePath,
        side: DiffSide,
    ) -> Result<Option<ChangedFile>, Error> {
        let base = self.path_entry(&comparison.merge_base, path)?;
        let head = self.path_entry(&comparison.head, path)?;
        if base == head {
            return Ok(None);
        }
        if let (Some((previous_entry_mode, previous_id)), Some((entry_mode, id))) = (base, head)
            && !previous_entry_mode.is_tree()
            && !entry_mode.is_tree()
        {
            return Self::entry(&Change::Modification {
                location: path.as_str().into(),
                previous_entry_mode,
                previous_id,
                entry_mode,
                id,
            })
            .map(Some);
        }
        self.changes(comparison)?
            .iter()
            .find(|change| {
                let name = match side {
                    DiffSide::Base => change.source_location(),
                    DiffSide::Head => change.location(),
                };
                name == path.as_str()
            })
            .map(Self::entry)
            .transpose()
    }

    /// Return the same metadata and line ranges as listing the full
    /// comparison, or none for an unchanged or missing file.
    /// # Errors
    /// Fails when the pinned objects cannot be read.
    pub fn changed_file(
        &self,
        comparison: &ComparisonIdentity,
        path: &RepoRelativePath,
    ) -> Result<Option<ChangedFile>, Error> {
        let mut file = self.changed_entry(comparison, path)?;
        if let Some(file) = &mut file {
            self.populate_hunks(file, EolMode::Exact)?;
        }
        Ok(file)
    }

    pub(crate) fn changed_entries(
        &self,
        comparison: &ComparisonIdentity,
    ) -> Result<Vec<ChangedFile>, Error> {
        let mut files = self
            .changes(comparison)?
            .iter()
            .map(Self::entry)
            .collect::<Result<Vec<_>, _>>()?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    pub(crate) fn read_blob_pair(&self, file: &ChangedFile) -> Result<BlobPair, Error> {
        // A gitlink names another repository's commit. Only read local blobs.
        let read = |side| {
            if file.mode(side) == Some(GitFileMode::Submodule) {
                return Ok(None);
            }
            file.blob_id(side)
                .map(|id| self.read_blob_bytes(id))
                .transpose()
        };
        Ok(BlobPair {
            base: read(DiffSide::Base)?,
            head: read(DiffSide::Head)?,
        })
    }

    /// Populate line ranges and keep the already decoded head for the next
    /// consumer. Reopening each object a second time is costly for loose blobs.
    fn populate_hunks(&self, file: &mut ChangedFile, eol: EolMode) -> Result<BlobPair, Error> {
        if file.base_blob_id == file.head_blob_id || file.head_mode == Some(GitFileMode::Submodule)
        {
            // A regular file can turn into a link, even with identical
            // bytes. Its base is still available for a private comment.
            let mut pair = BlobPair::default();
            if file.base_mode.is_some_and(GitFileMode::is_regular_file)
                && !file.head_mode.is_some_and(GitFileMode::is_regular_file)
                && let Some(id) = &file.base_blob_id
            {
                pair.base = Some(self.read_blob_bytes(id)?);
            }
            return Ok(pair);
        }
        let BlobPair { base, head } = self.read_blob_pair(file)?;
        if self.is_class(&file.path) || self.is_metadata(&file.path) {
            return Ok(BlobPair { base, head });
        }
        let summary = FileHunkSummary::aligned(
            base.as_deref().unwrap_or_default(),
            head.as_deref().unwrap_or_default(),
            eol,
        )?;
        file.added_lines = summary.added_lines;
        file.deletions = summary.deletions;
        Ok(BlobPair { base, head })
    }

    pub(crate) fn read_change(&self, file: &mut ChangedFile) -> Result<ChangeContent, Error> {
        self.read_aligned(file, EolMode::Exact)
    }

    pub(crate) fn read_aligned(
        &self,
        file: &mut ChangedFile,
        eol: EolMode,
    ) -> Result<ChangeContent, Error> {
        let pair = self.populate_hunks(file, eol)?;
        let jar = self.jars.as_ref().map(|_| {
            JarChange::classify(&EntryChange {
                path: file.path.as_str(),
                base: pair.base.as_deref(),
                head: pair.head.as_deref(),
                metadata: self.is_metadata(&file.path),
            })
        });
        // Generated listings have their own coordinates and no raw byte anchors.
        let base = if self.is_class(&file.path) || self.is_metadata(&file.path) {
            Vec::new()
        } else {
            pair.base.unwrap_or_default()
        };
        Ok(ChangeContent {
            jar,
            base,
            head: self.content(file, DiffSide::Head, pair.head)?,
        })
    }

    /// # Errors
    /// Fails if the committed trees or their blobs cannot be compared.
    pub fn list_changed_files(
        &self,
        comparison: &ComparisonIdentity,
    ) -> Result<Vec<ChangedFile>, Error> {
        let mut files = self.changed_entries(comparison)?;
        for file in &mut files {
            self.populate_hunks(file, EolMode::Exact)?;
        }
        Ok(files)
    }

    /// # Errors
    /// Fails if the object is unavailable or is not a blob.
    pub fn read_blob_bytes(&self, blob_id: &BlobId) -> Result<Vec<u8>, Error> {
        let mut blob = self
            .object(blob_id.as_str())?
            .try_into_blob()
            .map_err(Error::read("read blob"))?;
        Ok(blob.take_data())
    }

    /// # Errors
    /// Fails if a recorded head blob cannot be read.
    pub fn load_head_content(&self, file: &ChangedFile) -> Result<LoadedBlobContent, Error> {
        self.load_content(file, DiffSide::Head)
    }

    /// # Errors
    /// Fails if the selected object is missing or unreadable.
    pub fn load_content(
        &self,
        file: &ChangedFile,
        side: DiffSide,
    ) -> Result<LoadedBlobContent, Error> {
        self.content(file, side, None)
    }

    fn content(
        &self,
        file: &ChangedFile,
        side: DiffSide,
        cached: Option<Vec<u8>>,
    ) -> Result<LoadedBlobContent, Error> {
        let Some(blob_id) = file.blob_id(side).cloned() else {
            if side == DiffSide::Base {
                return Err(Error::invalid("no base blob for an added file"));
            }
            return Ok(LoadedBlobContent::NonAnchorable {
                blob_id: None,
                reason: NonAnchorableReason::DeletedOnHead,
                byte_len: 0,
            });
        };
        if let Some(mode) = file.mode(side)
            && !mode.is_regular_file()
        {
            return Ok(LoadedBlobContent::NonAnchorable {
                blob_id: Some(blob_id),
                reason: NonAnchorableReason::UnsupportedFileType,
                byte_len: 0,
            });
        }
        let bytes = match cached {
            Some(bytes) => bytes,
            None => self.read_blob_bytes(&blob_id)?,
        };
        let byte_len = bytes.len();
        let reason = if self.is_class(&file.path) || self.is_metadata(&file.path) {
            NonAnchorableReason::GeneratedEvidence
        } else if bytes.contains(&0) {
            NonAnchorableReason::BinaryContent
        } else if let Ok(text) = String::from_utf8(bytes) {
            return Ok(LoadedBlobContent::Utf8Text { blob_id, text });
        } else {
            NonAnchorableReason::InvalidUtf8
        };
        Ok(LoadedBlobContent::NonAnchorable {
            blob_id: Some(blob_id),
            reason,
            byte_len,
        })
    }
}
