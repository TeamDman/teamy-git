use super::FilesListOperation;
use crate::domain::ChangedFile;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewSource;
use crate::domain::SessionId;
use crate::store::SessionStore;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use std::fs;
use std::path::Component;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct ReviewFilePath {
    pub side: DiffSide,
    pub relative_path: RepoRelativePath,
    pub absolute_path: Option<String>,
    pub unavailable_reason: Option<String>,
}

impl ReviewFilePath {
    /// Resolve from the same pinned entry used by the diff, never the snapshot cache.
    /// # Errors
    /// Returns missing session, changed path, or pinned object errors.
    pub fn execute(
        store: &SessionStore,
        session: &SessionId,
        path: &RepoRelativePath,
    ) -> eyre::Result<Self> {
        let session = store.load_session(session)?;
        let (_, entry) = FilesListOperation::change(&session, path)?;
        let mut report = Self::from_entry(&session.source, &entry)?;
        report.check_current_location();
        Ok(report)
    }

    /// Pure metadata lookup for the file header. No filesystem I/O during layout.
    /// # Errors
    /// Rejects entries with neither comparison side.
    pub fn from_entry(source: &ReviewSource, entry: &ChangedFile) -> eyre::Result<Self> {
        let side = if entry.head_blob_id.is_some() {
            DiffSide::Head
        } else {
            DiffSide::Base
        };
        let relative_path = entry
            .path_on(side)
            .ok_or_else(|| eyre!("File has no pinned content"))?
            .clone();
        let resolved = Self::folder_location(source, side, &relative_path);
        let (absolute_path, unavailable_reason) = match resolved {
            Ok(path) => (Some(path), None),
            Err(error) => (None, Some(error.to_string())),
        };
        Ok(Self {
            side,
            relative_path,
            absolute_path,
            unavailable_reason,
        })
    }

    fn folder_location(
        source: &ReviewSource,
        side: DiffSide,
        relative: &RepoRelativePath,
    ) -> eyre::Result<String> {
        let pair = source
            .folders
            .as_ref()
            .ok_or_else(|| eyre!("Pinned Git and archive entries have no working file"))?;
        let root = match side {
            DiffSide::Head => Path::new(&pair.head),
            DiffSide::Base => {
                ensure!(
                    pair.base_git.is_none(),
                    "The original side is a pinned Git revision"
                );
                Path::new(&pair.base)
            }
        };
        ensure!(root.is_absolute(), "The saved folder is not absolute");
        let path = Path::new(relative.as_str());
        ensure!(
            path.components().all(|c| matches!(c, Component::Normal(_))),
            "Invalid folder-relative path"
        );
        // Join components for native separators, rejecting Windows drive/stream syntax.
        let mut result = root.to_path_buf();
        for component in relative.as_str().split('/') {
            ensure!(
                !cfg!(windows) || !component.contains(':'),
                "Invalid Windows path component"
            );
            result.push(component);
        }
        ensure!(
            result.starts_with(root),
            "Path outside the comparison folder"
        );
        Ok(Self::copyable_name(&result))
    }

    // Rust canonicalizes ordinary Windows drive paths to \\?\... . Prefer
    // a pasteable Explorer path for ordinary names. Keep extended paths where
    // dropping the prefix could change the name or exceed legacy limits.
    fn copyable_name(path: &Path) -> String {
        let raw = path.display().to_string();
        #[cfg(windows)]
        if let Some(rest) = raw.strip_prefix(r"\\?\")
            && rest.encode_utf16().count() < 260
            && !rest.split('\\').any(|part| part.ends_with(['.', ' ']))
        {
            if let Some(unc) = rest.strip_prefix(r"UNC\") {
                return format!(r"\\{unc}");
            }
            if rest.as_bytes().get(1..3) == Some(br":\") {
                return rest.to_owned();
            }
        }
        raw
    }

    /// The saved source is immutable but a working file can move after review creation.
    /// Check it only on an explicit copy or CLI request.
    pub fn check_current_location(&mut self) {
        if let Some(path) = &self.absolute_path
            && !fs::metadata(path).is_ok_and(|metadata| metadata.is_file())
        {
            self.unavailable_reason =
                Some("The original folder location no longer contains an accessible file".into());
            self.absolute_path = None;
        }
    }

    #[must_use]
    pub const fn side_label(&self) -> &'static str {
        match self.side {
            DiffSide::Head => "Updated",
            DiffSide::Base => "Original",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::BlobId;
    use crate::domain::FileChangeKind;
    use crate::domain::FolderPair;
    use crate::domain::FolderRevision;
    use crate::domain::GitObjectId;
    use tempfile::tempdir;

    #[cfg(windows)]
    #[test]
    fn ordinary_windows_locations_copy_as_explorer_paths() {
        let copy = |name| ReviewFilePath::copyable_name(Path::new(name));
        assert_eq!(copy(r"\\?\D:\work\new.txt"), r"D:\work\new.txt");
        assert_eq!(copy(r"\\?\UNC\box\share\new.txt"), r"\\box\share\new.txt");
        assert_eq!(copy(r"\\?\D:\work\new.txt."), r"\\?\D:\work\new.txt.");
        assert_eq!(
            copy(r"\\?\Volume{test}\new.txt"),
            r"\\?\Volume{test}\new.txt"
        );
    }

    #[test]
    fn renamed_and_deleted_sides_and_snapshot_only_locations() {
        let temp = tempdir().unwrap();
        let old = temp.path().join("original");
        let new = temp.path().join("updated");
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::write(old.join("a.txt"), "before").unwrap();
        fs::write(new.join("b.txt"), "after").unwrap();
        let mut source = ReviewSource {
            repo_path: "snapshot".into(),
            remote_url: None,
            pr_number: None,
            jars: None,
            folders: Some(FolderPair {
                base: old.display().to_string(),
                head: new.display().to_string(),
                base_git: None,
            }),
        };
        let mut entry = ChangedFile {
            path: RepoRelativePath::parse("b.txt").unwrap(),
            old_path: Some(RepoRelativePath::parse("a.txt").unwrap()),
            change_kind: FileChangeKind::Renamed,
            base_mode: None,
            head_mode: None,
            base_blob_id: Some(BlobId::parse("a".repeat(40)).unwrap()),
            head_blob_id: Some(BlobId::parse("b".repeat(40)).unwrap()),
            added_lines: vec![],
            deletions: vec![],
        };
        let mut updated = ReviewFilePath::from_entry(&source, &entry).unwrap();
        updated.check_current_location();
        assert_eq!(updated.side, DiffSide::Head);
        assert_eq!(
            updated.absolute_path,
            Some(new.join("b.txt").display().to_string())
        );
        entry.head_blob_id = None;
        entry.change_kind = FileChangeKind::Deleted;
        let mut deleted = ReviewFilePath::from_entry(&source, &entry).unwrap();
        deleted.check_current_location();
        assert_eq!(deleted.side, DiffSide::Base);
        assert_eq!(deleted.relative_path.as_str(), "a.txt");
        assert_eq!(
            deleted.absolute_path,
            Some(old.join("a.txt").display().to_string())
        );
        source.folders.as_mut().unwrap().base_git = Some(FolderRevision {
            commit: GitObjectId::parse("c".repeat(40)).unwrap(),
            revision: "main".into(),
            prefix: None,
        });
        assert!(
            ReviewFilePath::from_entry(&source, &entry)
                .unwrap()
                .absolute_path
                .is_none()
        );
        source.folders = None;
        assert!(
            ReviewFilePath::from_entry(&source, &entry)
                .unwrap()
                .absolute_path
                .is_none()
        );
    }
}
