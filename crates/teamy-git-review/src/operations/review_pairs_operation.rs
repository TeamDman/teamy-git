use super::JarPaths;
use super::MatchedFolder;
use super::ReviewFoldersOperation;
use super::ReviewPairsReport;
use super::TagMatching;
use super::jar_pattern::JarPattern;
use crate::domain::FolderPair;
use crate::git_review::GitReviewReader;
use eyre::WrapErr;
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::path::absolute;

#[derive(Debug)]
pub struct ReviewPairsOperation;

impl ReviewPairsOperation {
    /// # Errors
    /// Reports missing roots, unreadable folders and invalid local tag targets.
    pub fn inspect(
        base: &Path,
        head: &Path,
        tags: Option<&TagMatching>,
    ) -> eyre::Result<ReviewPairsReport> {
        Self::plan(base, head, tags).map(|(report, _)| report)
    }

    pub(super) fn plan(
        base: &Path,
        head: &Path,
        tags: Option<&TagMatching>,
    ) -> eyre::Result<(ReviewPairsReport, Option<GitReviewReader>)> {
        let Some(tags) = tags else {
            return Ok((Self::execute(base, head)?, None));
        };
        eyre::ensure!(
            !base.as_os_str().is_empty() && !head.as_os_str().is_empty(),
            "Choose a base repository and a head folder first"
        );
        let reader = GitReviewReader::open_root(base)?;
        let report = tags.discover(&reader, &absolute(head)?)?;
        Ok((report, Some(reader)))
    }

    /// Inspect only immediate children and the src directory at each common
    /// name. Do not load file contents or follow links inside either root.
    /// # Errors
    /// Reports unreadable directories or names that cannot be represented.
    pub fn execute(base: &Path, head: &Path) -> eyre::Result<ReviewPairsReport> {
        eyre::ensure!(
            !base.as_os_str().is_empty() && !head.as_os_str().is_empty(),
            "Choose two parent folders first"
        );
        let base = absolute(base)?;
        let head = absolute(head)?;
        let before = Self::names(&base)?;
        let after = Self::names(&head)?;
        let mut pairs = Vec::new();
        for name in before.intersection(&after) {
            let has_source = Self::source(&base.join(name))? && Self::source(&head.join(name))?;
            pairs.push(MatchedFolder {
                name: name.clone(),
                base_git: None,
                source: has_source.then(|| format!("{name}/src")),
            });
        }
        Ok(ReviewPairsReport {
            jars: None,
            roots: FolderPair {
                base_git: None,
                base: base.display().to_string(),
                head: head.display().to_string(),
            },
            pairs,
            base_only: before.difference(&after).cloned().collect(),
            head_only: after.difference(&before).cloned().collect(),
        })
    }

    /// Display the directory that varies across versions of this build.
    #[must_use]
    pub fn jar_version(path: &Path) -> Option<&str> {
        if path.components().any(|part| part.as_os_str() == "*") {
            return Some("*");
        }
        JarPattern::version(path)?.file_name()?.to_str()
    }

    /// Suggest matching version patterns only when both sample JARs
    /// identify the same named target using a conventional build location.
    #[must_use]
    pub fn jar_siblings(base: &Path, head: &Path) -> Option<(PathBuf, PathBuf)> {
        let (left, a) = JarPattern::sibling(base)?;
        let (right, b) = JarPattern::sibling(head)?;
        (left == right).then_some((a, b))
    }

    /// Match the same immediate folder name under two JAR patterns. Probe
    /// the exact paths only, without reading or unpacking any archive.
    /// # Errors
    /// Rejects invalid placeholders, unreadable roots and unsafe child paths.
    pub fn jars(base: &Path, head: &Path) -> eyre::Result<ReviewPairsReport> {
        let siblings = Self::jar_siblings(base, head);
        let (base, head) = siblings
            .as_ref()
            .map_or((base, head), |(a, b)| (a.as_path(), b.as_path()));
        let base = JarPattern::parse(base).wrap_err("Base JAR pattern")?;
        let head = JarPattern::parse(head).wrap_err("Head JAR pattern")?;
        let before = base.names()?;
        let after = head.names()?;
        let pairs = before
            .intersection(&after)
            .map(|name| MatchedFolder {
                name: name.clone(),
                base_git: None,
                source: None,
            })
            .collect();
        let name = |root: &Path| {
            root.to_str()
                .map(str::to_owned)
                .ok_or_else(|| eyre::eyre!("JAR root is not UTF-8"))
        };
        Ok(ReviewPairsReport {
            roots: FolderPair {
                base_git: None,
                base: name(&base.root)?,
                head: name(&head.root)?,
            },
            jars: Some(JarPaths {
                base: base.file,
                head: head.file,
            }),
            pairs,
            base_only: before.difference(&after).cloned().collect(),
            head_only: after.difference(&before).cloned().collect(),
        })
    }

    pub(super) fn names(root: &Path) -> eyre::Result<BTreeSet<String>> {
        let mut children = BTreeSet::new();
        for item in
            fs::read_dir(root).wrap_err_with(|| format!("Cannot list {}", root.display()))?
        {
            let entry = item?;
            let ty = entry.file_type()?;
            if !ty.is_dir()
                || entry.file_name().eq_ignore_ascii_case(".git")
                || ReviewFoldersOperation::is_link(&entry, ty)?
            {
                continue;
            }
            let name = entry.file_name().into_string().map_err(|name| {
                eyre::eyre!("Folder name {name:?} in {} is not UTF-8", root.display())
            })?;
            children.insert(name);
        }
        Ok(children)
    }

    pub(super) fn source(root: &Path) -> eyre::Result<bool> {
        Self::directory(&root.join("src"))
    }

    /// Recheck an exact key from discovery immediately before staging it.
    /// This avoids rescanning the other children for each pair in a batch.
    pub(super) fn selected(root: &Path, key: &str) -> eyre::Result<PathBuf> {
        let mut path = root.to_owned();
        for part in key.split('/') {
            eyre::ensure!(
                matches!(
                    Path::new(part).components().next(),
                    Some(Component::Normal(_))
                ) && !part.contains('\\')
                    && !part.eq_ignore_ascii_case(".git"),
                "Invalid folder key {key:?}"
            );
            path.push(part);
            eyre::ensure!(
                Self::directory(&path)?,
                "Folder pair {key:?} disappeared or became a link. Match folders again."
            );
        }
        Ok(path)
    }

    pub(super) fn directory(path: &Path) -> eyre::Result<bool> {
        Ok(Self::file_type(path)?.is_some_and(|kind| kind.is_dir()))
    }

    pub(super) fn regular_file(path: &Path) -> eyre::Result<bool> {
        Ok(Self::file_type(path)?.is_some_and(|kind| kind.is_file()))
    }

    fn file_type(path: &Path) -> eyre::Result<Option<fs::FileType>> {
        let metadata = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(error).wrap_err_with(|| format!("Cannot inspect {}", path.display()));
            }
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                return Ok(None);
            }
        }
        Ok(Some(metadata.file_type()))
    }
}
