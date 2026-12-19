use crate::domain::GitObjectId;
use crate::domain::LineRange;
use crate::domain::RepoRelativePath;
use facet::Facet;
use percent_encoding::percent_decode_str;
use teamy_git_github::GithubRepository;

/// Link destinations are identifiers in immutable Git trees, never operating system paths.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[repr(u8)]
pub enum LinkTarget {
    Local {
        path: RepoRelativePath,
        fragment: Option<String>,
    },
    Github {
        repository: String,
        commit: GitObjectId,
        path: RepoRelativePath,
        fragment: Option<String>,
    },
    External,
    Unsupported,
}

impl LinkTarget {
    pub(super) fn parse(origin: &RepoRelativePath, url: &str) -> Self {
        if url.chars().any(char::is_control) || url.contains('\\') {
            return Self::Unsupported;
        }
        if let Some(rest) = url.strip_prefix("https://github.com/") {
            return Self::permalink(rest).unwrap_or(Self::External);
        }
        if url.starts_with("https://") || url.starts_with("http://") {
            return Self::External;
        }
        Self::relative(origin, url).unwrap_or(Self::Unsupported)
    }

    /// Decode once, before checking path components. A malformed percent escape
    /// must not accidentally select a different file or fall back to a worktree.
    fn decode(value: &str) -> Option<String> {
        if value.split('%').skip(1).any(|chunk| {
            !chunk
                .as_bytes()
                .get(..2)
                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit))
        }) {
            return None;
        }
        let decoded = percent_decode_str(value).decode_utf8().ok()?;
        (!decoded.chars().any(char::is_control) && !decoded.contains('\\'))
            .then(|| decoded.into_owned())
    }

    fn parts(url: &str) -> Option<(&str, Option<String>)> {
        let (path, fragment) = url.split_once('#').unwrap_or((url, ""));
        if path.contains('?') {
            return None;
        }
        let fragment = if fragment.is_empty() {
            None
        } else {
            Some(Self::decode(fragment)?)
        };
        Some((path, fragment))
    }

    fn permalink(value: &str) -> Option<Self> {
        let (path, fragment) = Self::parts(value)?;
        let (repo, remaining) = path.split_once("/blob/")?;
        let (oid, raw) = remaining.split_once('/')?;
        let repository = GithubRepository::parse(repo).ok()?;
        if repository.to_string() != repo {
            return None;
        }
        Some(Self::Github {
            repository: repo.to_owned(),
            commit: GitObjectId::parse(oid).ok()?,
            path: RepoRelativePath::parse(Self::decode(raw)?).ok()?,
            fragment,
        })
    }

    fn relative(origin: &RepoRelativePath, url: &str) -> Option<Self> {
        let (raw, fragment) = Self::parts(url)?;
        if raw.is_empty() {
            return fragment.is_some().then(|| Self::Local {
                path: origin.clone(),
                fragment,
            });
        }
        let path = Self::decode(raw)?;
        if path.contains(':') || path.ends_with('/') {
            return None;
        }
        let mut components = origin.as_str().split('/').collect::<Vec<_>>();
        components.pop();
        let mut parts = path.split('/').peekable();
        while let Some(component) = parts.next() {
            match component {
                "" => return None,
                "." | ".." if parts.peek().is_none() => return None,
                "." => {}
                ".." => {
                    components.pop()?;
                }
                part => components.push(part),
            }
        }
        Some(Self::Local {
            path: RepoRelativePath::parse(components.join("/")).ok()?,
            fragment,
        })
    }

    #[must_use]
    pub fn line_range(fragment: &str) -> Option<LineRange> {
        fn line_number(part: &str) -> Option<usize> {
            let digits = part.strip_prefix('L')?;
            if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            digits.parse().ok()
        }
        let (start, end) = fragment.split_once('-').unwrap_or((fragment, fragment));
        LineRange::new(line_number(start)?, line_number(end)?).ok()
    }
}

#[test]
fn treats_permalinks_and_relative_references_as_tree_paths() {
    let path = RepoRelativePath::parse("src/deep/README.md").unwrap();
    let local = |url| LinkTarget::parse(&path, url);
    assert_eq!(
        local(".././caf%C3%A9%20menu.md#%F0%9F%8C%8D"),
        LinkTarget::Local {
            path: RepoRelativePath::parse("src/café menu.md").unwrap(),
            fragment: Some("🌍".to_owned()),
        }
    );
    assert_eq!(
        local("#details"),
        LinkTarget::Local {
            path: path.clone(),
            fragment: Some("details".into())
        }
    );
    for url in [
        "",
        "..",
        "../..",
        "https:%2f%2fexample.org",
        "/file.md",
        "//host/a",
        "a//file",
        "c:/foo",
        "file:///etc/a",
        "javascript:alert(1)",
        "..%2f../%2E%2E/a",
        "a%5cb",
        "%00",
        "%aa",
        "a%2",
        "a?x=1",
        "a%2Fb/",
    ] {
        assert_eq!(local(url), LinkTarget::Unsupported, "{url}");
    }
    for url in [
        "https://github.com/owner/name/blob/main/file",
        "https://github.com/owner/name/blob/abc/file",
        "https://example.com",
        "https://github.com.evil/org/repo",
    ] {
        assert_eq!(local(url), LinkTarget::External);
    }
    let oid = "a".repeat(64);
    assert_eq!(
        local(&format!(
            "https://github.com/owner/repo/blob/{oid}/a/b%20c.rs#L10-L20"
        )),
        LinkTarget::Github {
            repository: "owner/repo".to_owned(),
            commit: GitObjectId::parse(oid).unwrap(),
            path: RepoRelativePath::parse("a/b c.rs").unwrap(),
            fragment: Some("L10-L20".into()),
        }
    );
    for fragment in [
        "L0",
        "L-1",
        "L+2",
        "L2-3",
        "L3-L1",
        "L2-L3-L4",
        "L1-L0",
        "L999999999999999999999999",
    ] {
        assert_eq!(LinkTarget::line_range(fragment), None);
    }
    assert_eq!(
        LinkTarget::line_range("L42"),
        Some(LineRange::new(42, 42).unwrap())
    );
    assert_eq!(
        LinkTarget::line_range("L10-L20"),
        Some(LineRange::new(10, 20).unwrap())
    );
}
