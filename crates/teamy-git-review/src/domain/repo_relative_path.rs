use core::fmt;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[facet(transparent)]
pub struct RepoRelativePath(String);

impl RepoRelativePath {
    /// # Errors
    /// Rejects absolute paths, invalid separators, traversal and control delimiters.
    pub fn parse(raw: impl AsRef<str>) -> eyre::Result<Self> {
        let raw = raw.as_ref();
        eyre::ensure!(
            !raw.contains(['\0', '\r', '\n', '\\'])
                && !raw.split('/').any(|part| matches!(part, "" | "." | "..")),
            "invalid repository path"
        );
        Ok(Self(raw.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or_default()
    }

    #[must_use]
    pub fn extension(&self) -> Option<&str> {
        self.file_name()
            .rsplit_once('.')
            .filter(|(stem, _)| !stem.is_empty())
            .map(|(_, ext)| ext)
    }

    #[must_use]
    pub fn is_markdown(&self) -> bool {
        self.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("md") || s.eq_ignore_ascii_case("markdown"))
    }

    /// Compare complete path components, keeping similarly named siblings distinct.
    #[must_use]
    pub fn at_or_below(&self, folder: &Self) -> bool {
        self == folder
            || self
                .0
                .strip_prefix(folder.as_str())
                .is_some_and(|tail| tail.starts_with('/'))
    }

    #[must_use]
    pub fn parent_dirs(&self) -> Vec<Self> {
        self.0
            .char_indices()
            .filter(|&(_, ch)| ch == '/')
            .map(|(i, _)| Self(self.0[..i].to_owned()))
            .collect()
    }
}

impl fmt::Display for RepoRelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.as_str(), f)
    }
}

#[test]
fn repository_components() {
    for path in ["", "/a", "a/", "a//b", "a/../b", "a/.", "a\\b", "a\nb"] {
        let _ = RepoRelativePath::parse(path).unwrap_err();
    }
    let path = RepoRelativePath::parse("a/b/C.MD").unwrap();
    assert!(path.is_markdown());
    assert_eq!(path.parent_dirs()[1].as_str(), "a/b");
}
