use super::FileChangeKind;
use super::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct FileFilter {
    pub query: String,
    pub kind: Option<FileChangeKind>,
}

impl FileFilter {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kind.is_none() && self.query.trim().is_empty()
    }

    /// Forward slashes and pasted Windows separators are interchangeable.
    /// All words must match. A renamed file is searchable by either name.
    pub fn predicate(
        &self,
    ) -> impl Fn(&RepoRelativePath, Option<&RepoRelativePath>, FileChangeKind) -> bool + '_ {
        let words: Vec<_> = self
            .query
            .split_whitespace()
            .map(|term| term.to_lowercase().replace('\\', "/"))
            .collect();
        move |path, old, kind| {
            if self.kind.is_some_and(|wanted| wanted != kind) {
                return false;
            }
            if words.is_empty() {
                return true;
            }
            let name = path.as_str().to_lowercase();
            let previous = old.map(|value| value.as_str().to_lowercase());
            words.iter().all(|word| {
                name.contains(word) || previous.as_ref().is_some_and(|s| s.contains(word))
            })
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
    };
    let matches = filter.predicate();
    assert!(matches(&new, Some(&old), FileChangeKind::Renamed));
    assert!(!matches(&new, None, FileChangeKind::Renamed));
    assert!(!matches(&new, Some(&old), FileChangeKind::Added));
}
