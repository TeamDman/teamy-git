use super::ContentFilter;
use super::FileChangeKind;
use super::JarChange;
use super::JarKind;
use super::PathQuery;
use super::RepoRelativePath;
use super::ReviewStatus;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct FileFilter {
    pub query: String,
    pub kind: Option<FileChangeKind>,
    #[facet(default)]
    pub status: Option<ReviewStatus>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub content: Option<ContentFilter>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jar_kind: Option<JarKind>,
}

impl FileFilter {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.jar_kind.is_none()
            && self.content.is_none()
            && self.kind.is_none()
            && self.status.is_none()
            && self.query.trim().is_empty()
    }

    #[must_use]
    pub fn matches_jar(&self, change: Option<&JarChange>) -> bool {
        self.jar_kind
            .is_none_or(|wanted| change.is_some_and(|entry| entry.kind == wanted))
    }

    /// Apply the metadata portion of the filter before loading blobs.
    /// Forward slashes and pasted Windows separators are interchangeable.
    /// All words must match. A renamed file is searchable by either name.
    pub fn predicate(
        &self,
    ) -> impl Fn(&RepoRelativePath, Option<&RepoRelativePath>, FileChangeKind, ReviewStatus) -> bool + '_
    {
        let query = PathQuery::new(&self.query);
        move |path, old, kind, status| {
            if self.status.is_some_and(|wanted| wanted != status) {
                return false;
            }
            if self.kind.is_some_and(|wanted| wanted != kind) {
                return false;
            }
            query.matches(path, old)
        }
    }
}

#[test]
fn path_terms_accept_windows_paths_and_old_names() {
    let new = RepoRelativePath::parse("src/main/Screen.java").unwrap();
    let old = RepoRelativePath::parse("legacy/Old.java").unwrap();
    let filter = FileFilter {
        query: r"  SRC\Main  screen old ".into(),
        kind: Some(FileChangeKind::Renamed),
        status: Some(ReviewStatus::Pending),
        content: None,
        jar_kind: None,
    };
    let matches = filter.predicate();
    assert!(!matches(
        &new,
        Some(&old),
        FileChangeKind::Renamed,
        ReviewStatus::Reviewed
    ));
    assert!(matches(
        &new,
        Some(&old),
        FileChangeKind::Renamed,
        ReviewStatus::Pending
    ));
    assert!(!matches(
        &new,
        None,
        FileChangeKind::Renamed,
        ReviewStatus::Pending
    ));
    assert!(!matches(
        &new,
        Some(&old),
        FileChangeKind::Added,
        ReviewStatus::Pending
    ));
}
