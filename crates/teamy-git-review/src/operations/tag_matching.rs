use super::MatchedFolder;
use super::ReviewPairsOperation;
use super::ReviewPairsReport;
use crate::domain::FolderPair;
use crate::domain::FolderRevision;
use crate::domain::GitObjectId;
use crate::domain::RepoRelativePath;
use crate::git_review::GitReviewReader;
use eyre::WrapErr;
use gix::bstr::ByteSlice;
use std::collections::BTreeMap;
use std::path::Path;

/// Match the nonempty suffix of a local tag to one immediate child of the
/// head directory. The tag, folder and tree prefixes are literal strings.
#[derive(Clone, Debug)]
pub struct TagMatching {
    tag: String,
    folder: String,
    prefix: Option<RepoRelativePath>,
    expected: BTreeMap<String, FolderRevision>,
}

impl TagMatching {
    /// # Errors
    /// Rejects missing or invalid prefixes before opening either source.
    pub fn parse(
        tag: Option<&str>,
        folder: Option<&str>,
        prefix: Option<&str>,
    ) -> eyre::Result<Option<Self>> {
        let Some(tag) = tag else {
            eyre::ensure!(
                folder.is_none() && prefix.is_none(),
                "--folder-prefix and --base-prefix require --tag-prefix when matching tags."
            );
            return Ok(None);
        };
        let tag = tag.strip_prefix("refs/tags/").unwrap_or(tag);
        eyre::ensure!(
            !tag.is_empty()
                && !tag.starts_with('/')
                && !tag.contains("..")
                && !tag.contains("//")
                && !tag.contains(['\\', ':', '*', '?', '[', '^', '~'])
                && !tag.chars().any(|c| c.is_whitespace() || c.is_control()),
            "Choose a literal nonempty tag prefix such as 4.34.0-."
        );
        let folder = folder.unwrap_or_default();
        eyre::ensure!(
            !folder.contains(['/', '\\', ':', '*', '?']) && !folder.chars().any(char::is_control),
            "Choose a literal folder prefix without path separators, such as mc-."
        );
        let prefix = prefix
            .map(|p| RepoRelativePath::parse(p.replace('\\', "/")))
            .transpose()?;
        Ok(Some(Self {
            tag: format!("refs/tags/{tag}"),
            folder: folder.to_owned(),
            prefix,
            expected: BTreeMap::new(),
        }))
    }

    /// Remember the pins shown in the picker. A tag moving between selection
    /// and submission must not silently change a review's baseline.
    ///
    /// # Errors
    /// Rejects unlisted keys or a selection from an ordinary folder comparison.
    pub fn expect_selection(
        mut self,
        report: &ReviewPairsReport,
        keys: &[String],
    ) -> eyre::Result<Self> {
        self.expected.clear();
        for key in keys {
            let pin = report
                .resolve(key)?
                .base_git
                .ok_or_else(|| eyre::eyre!("Expected a local tag for {key}"))?;
            self.expected.insert(pin.revision.clone(), pin);
        }
        Ok(self)
    }

    /// Commits confirmed by the user, in tag order.
    pub fn selected_pins(&self) -> impl Iterator<Item = &FolderRevision> {
        self.expected.values()
    }

    pub(super) fn discover(
        &self,
        reader: &GitReviewReader,
        head: &Path,
    ) -> eyre::Result<ReviewPairsReport> {
        let mut after = ReviewPairsOperation::names(head)?;
        after.retain(|name| name.starts_with(&self.folder) && name.len() > self.folder.len());
        let mut base_only = Vec::new();
        let mut pairs = Vec::new();
        // Enumerate refs/tags directly. Never interpret a directory name as a
        // revision expression or resolve a similarly named branch.
        for reference in reader.repository().references()?.tags()? {
            let mut reference = reference?;
            let raw = reference.name().as_bstr();
            let Some(suffix) = raw.strip_prefix(self.tag.as_bytes()) else {
                continue;
            };
            if suffix.is_empty() || suffix.contains(&b'/') {
                continue;
            }
            let name = format!("{}{}", self.folder, suffix.to_str()?);
            let revision = raw.to_str()?.to_owned();
            if !after.remove(&name) {
                base_only.push(revision);
                continue;
            }
            let commit = reference
                .peel_to_commit()
                .wrap_err_with(|| format!("Cannot read the commit for {revision}"))?;
            let pin = FolderRevision {
                revision,
                commit: GitObjectId::parse(commit.id.to_string())?,
                prefix: self.prefix.clone(),
            };
            pin.validate()?;
            if let Some(expected) = self.expected.get(&pin.revision) {
                eyre::ensure!(
                    *expected == pin,
                    "The tag {} changed since selection. Match tags again before opening the review.",
                    pin.revision
                );
            }
            let source =
                ReviewPairsOperation::source(&head.join(&name))?.then(|| format!("{name}/src"));
            pairs.push(MatchedFolder {
                name,
                source,
                base_git: Some(pin),
            });
        }
        pairs.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        base_only.sort_unstable();
        Ok(ReviewPairsReport {
            jars: None,
            roots: FolderPair {
                base_git: None,
                base: reader.repo_path().display().to_string(),
                head: head.display().to_string(),
            },
            pairs,
            base_only,
            head_only: after.into_iter().collect(),
        })
    }
}
