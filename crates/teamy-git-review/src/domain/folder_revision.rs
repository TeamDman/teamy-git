use super::GitObjectId;
use super::RepoRelativePath;
use facet::Facet;

/// The actual Git input of a folder review. The comparison commits refer
/// to the local snapshot, whose trees contain only the changed entries.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FolderRevision {
    pub revision: String,
    pub commit: GitObjectId,
    pub prefix: Option<RepoRelativePath>,
}

impl FolderRevision {
    /// # Errors
    /// Rejects invalid revision labels, commit IDs and subdirectory paths.
    pub fn validate(&self) -> eyre::Result<()> {
        eyre::ensure!(
            !self.revision.trim().is_empty() && !self.revision.contains(['\0', '\n', '\r', ':']),
            "invalid folder revision"
        );
        GitObjectId::parse(self.commit.as_str())?;
        if let Some(prefix) = &self.prefix {
            RepoRelativePath::parse(prefix.as_str())?;
        }
        Ok(())
    }
}
