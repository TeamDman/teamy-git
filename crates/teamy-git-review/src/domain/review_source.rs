use super::FolderPair;
use super::JarPair;
use facet::Facet;
use std::path::Path;
use teamy_git_github::GithubRepository;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ReviewSource {
    pub repo_path: String,
    pub remote_url: Option<String>,
    pub pr_number: Option<u64>,
    #[facet(default)]
    pub folders: Option<FolderPair>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jars: Option<Box<JarPair>>,
}

impl ReviewSource {
    #[must_use]
    pub fn changed_paths_only(&self) -> bool {
        self.folders.is_some() || self.jars.is_some()
    }
    /// Prefer the public repository name over a generated snapshot directory.
    #[must_use]
    pub fn repository_name(&self) -> String {
        if let Some(jars) = &self.jars {
            return jars.names().1.into();
        }
        if let Some(remote) = self.remote_url.as_deref()
            && let Ok(repository) = GithubRepository::parse(remote)
        {
            return repository.to_string();
        }
        Path::new(&self.repo_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&self.repo_path)
            .trim_end_matches(".git")
            .to_owned()
    }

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
        if let Some(jars) = &self.jars {
            eyre::ensure!(
                self.folders.is_none() && self.pr_number.is_none() && self.remote_url.is_none(),
                "invalid JAR review source"
            );
            jars.validate()?;
        }
        if let Some(pair) = &self.folders {
            eyre::ensure!(
                self.pr_number.is_none() && self.remote_url.is_none(),
                "a folder snapshot cannot be a pull request"
            );
            if let Some(pin) = &pair.base_git {
                pin.validate()?;
            }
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
