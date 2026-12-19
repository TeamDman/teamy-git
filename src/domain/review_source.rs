use super::FolderPair;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewSource {
    pub repo_path: String,
    pub remote_url: Option<String>,
    pub pr_number: Option<u64>,
    #[facet(default)]
    pub folders: Option<FolderPair>,
}

impl ReviewSource {
    /// # Errors
    /// Rejects empty paths, line breaks, NUL and PR number zero.
    pub fn validate(&self) -> eyre::Result<()> {
        let forbidden = ['\0', '\r', '\n'];
        eyre::ensure!(
            !self.repo_path.trim().is_empty() && !self.repo_path.contains(forbidden),
            "invalid repository path"
        );
        eyre::ensure!(
            !self
                .remote_url
                .as_ref()
                .is_some_and(|s| s.contains(forbidden)),
            "invalid remote URL"
        );
        eyre::ensure!(self.pr_number != Some(0), "invalid PR number");
        if let Some(pair) = &self.folders {
            eyre::ensure!(
                self.pr_number.is_none() && self.remote_url.is_none(),
                "a folder snapshot cannot be a pull request"
            );
            for path in [&pair.base, &pair.head] {
                eyre::ensure!(
                    !path.is_empty() && !path.contains(forbidden),
                    "invalid snapshot source path"
                );
            }
        }
        Ok(())
    }
}
