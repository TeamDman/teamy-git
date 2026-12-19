use super::snapshot_path::Input;
use super::snapshot_path::SnapshotPath;
use crate::domain::BlobId;
use crate::domain::FolderRevision;
use crate::domain::PathQuery;
use crate::domain::PinnedEntryKind;
use crate::domain::RepoRelativePath;
use crate::git_review::GitReviewReader;
use gix::objs::tree::EntryKind;
use std::collections::BTreeMap;
use std::mem;
use teamy_cancellation::CancellationScope;

pub(super) type Entries = BTreeMap<RepoRelativePath, Input>;

/// Keep tree metadata in memory. The pack writer reads one Git object
/// at a time while workers prefetch bounded chunks from local files.
#[derive(Debug)]
pub(super) enum SnapshotBase<'a> {
    Folder(Entries),
    Git {
        reader: &'a GitReviewReader,
        files: BTreeMap<RepoRelativePath, (EntryKind, BlobId)>,
    },
}

impl<'a> SnapshotBase<'a> {
    pub fn pinned(
        reader: &'a GitReviewReader,
        pin: &FolderRevision,
        cancel: &CancellationScope,
    ) -> eyre::Result<Self> {
        cancel.bail_if_cancelled()?;
        let listing = reader.list_pinned(
            &pin.commit,
            pin.prefix.as_ref(),
            PathQuery::default(),
            true,
            0,
            usize::MAX,
        )?;
        eyre::ensure!(
            listing.skipped == 0,
            "The pinned Git directory contains {} unsupported entries. Choose a subtree without links, submodules or unsupported paths.",
            listing.skipped
        );
        let mut files = BTreeMap::new();
        for item in listing.entries {
            cancel.bail_if_cancelled()?;
            let kind = match item.kind {
                PinnedEntryKind::Directory => continue,
                PinnedEntryKind::Executable => EntryKind::BlobExecutable,
                PinnedEntryKind::File => EntryKind::Blob,
            };
            let relative = if let Some(prefix) = &pin.prefix {
                let name = item
                    .path
                    .as_str()
                    .strip_prefix(prefix.as_str())
                    .and_then(|p| p.strip_prefix('/'))
                    .ok_or_else(|| eyre::eyre!("Unexpected Git path outside {prefix}"))?;
                RepoRelativePath::parse(name)?
            } else {
                item.path
            };
            eyre::ensure!(
                !relative
                    .as_str()
                    .split('/')
                    .any(|part| part.eq_ignore_ascii_case(".git")),
                "Cannot compare a .git entry in the pinned tree."
            );
            let id = BlobId::parse(item.object_id.as_str())?;
            eyre::ensure!(
                files.insert(relative, (kind, id)).is_none(),
                "Duplicate path in the pinned Git tree."
            );
        }
        Ok(Self::Git { reader, files })
    }

    pub fn len(&self) -> usize {
        match self {
            Self::Folder(entries) => entries.len(),
            Self::Git { files, .. } => files.len(),
        }
    }

    pub fn plan(&mut self, mut head: Entries) -> Vec<SnapshotPath> {
        let mut paths = Vec::with_capacity(self.len().max(head.len()));
        let mut add = |relative: RepoRelativePath, base: Option<Input>| {
            let after = head.remove(&relative);
            paths.push(SnapshotPath {
                relative,
                base,
                head: after,
            });
        };
        match self {
            Self::Folder(files) => {
                for (path, input) in mem::take(files) {
                    add(path, Some(input));
                }
            }
            Self::Git { files, .. } => {
                for path in files.keys() {
                    add(path.clone(), None);
                }
            }
        }
        paths.extend(head.into_iter().map(|(relative, input)| SnapshotPath {
            relative,
            base: None,
            head: Some(input),
        }));
        paths
    }

    pub fn read(
        &self,
        relative: &RepoRelativePath,
        disk: Option<(EntryKind, Vec<u8>)>,
    ) -> eyre::Result<Option<(EntryKind, Vec<u8>)>> {
        if let Self::Git { reader, files } = self
            && let Some((kind, id)) = files.get(relative)
        {
            return Ok(Some((*kind, reader.read_blob_bytes(id)?)));
        }
        Ok(disk)
    }
}
