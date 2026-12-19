use super::ChangedFileReport;
use super::TreeEntry;
use crate::domain::FileChangeKind;
use crate::domain::JarChange;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use facet::Facet;

/// A folder can span a chain of directories with just one child. Its path
/// always identifies the innermost directory and its label shows the chain.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct TreeRow {
    pub path: RepoRelativePath,
    pub label: String,
    pub depth: usize,
    #[facet(flatten)]
    pub entry: TreeEntry,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jar: Option<Box<JarChange>>,
    pub file_count: usize,
    pub reviewed_count: usize,
    pub added_line_count: usize,
    pub deleted_line_count: usize,
}

impl TreeRow {
    pub(super) fn folder(path: RepoRelativePath, depth: usize) -> Self {
        Self {
            path,
            label: String::new(),
            depth,
            entry: TreeEntry::Folder { expanded: true },
            file_count: 0,
            reviewed_count: 0,
            jar: None,
            added_line_count: 0,
            deleted_line_count: 0,
        }
    }

    pub(super) fn file(path: &RepoRelativePath, change_kind: FileChangeKind) -> Self {
        Self {
            path: path.clone(),
            label: path.file_name().to_owned(),
            depth: 0,
            entry: TreeEntry::File { change_kind },
            file_count: 1,
            reviewed_count: 0,
            jar: None,
            added_line_count: 0,
            deleted_line_count: 0,
        }
    }

    pub(super) fn add(&mut self, file: &Self) {
        self.file_count += 1;
        self.reviewed_count += file.reviewed_count;
        self.added_line_count += file.added_line_count;
        self.deleted_line_count += file.deleted_line_count;
    }

    #[must_use]
    pub const fn is_folder(&self) -> bool {
        matches!(self.entry, TreeEntry::Folder { .. })
    }
}

impl From<&ChangedFileReport> for TreeRow {
    fn from(file: &ChangedFileReport) -> Self {
        Self {
            reviewed_count: usize::from(file.status == ReviewStatus::Reviewed),
            jar: file.jar.clone().map(Box::new),
            added_line_count: file.added_line_count,
            deleted_line_count: file.deleted_line_count,
            ..Self::file(&file.path, file.change_kind)
        }
    }
}
