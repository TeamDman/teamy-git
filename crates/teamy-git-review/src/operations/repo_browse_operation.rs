use super::FolderEntry;
use super::RepoBrowseReport;
use super::RepoListOperation;
use eyre::WrapErr;
use std::fs;
use std::path::Path;
use std::path::absolute;

#[derive(Debug)]
pub struct RepoBrowseOperation;

impl RepoBrowseOperation {
    /// # Errors
    /// Fails if the selected directory or one of its names cannot be read.
    pub fn execute(path: &Path) -> eyre::Result<RepoBrowseReport> {
        Self::browse(path, false)
    }

    /// List subfolders and optionally the JARs directly in this directory.
    /// When the input names a JAR, start in its containing folder.
    /// # Errors
    /// Fails if the directory or one of the selected names cannot be read.
    pub fn browse(path: &Path, include_jars: bool) -> eyre::Result<RepoBrowseReport> {
        Self::search(path, include_jars, "")
    }

    /// Filter by name before probing children for Git markers.
    /// # Errors
    /// Fails if the directory or one of the selected names cannot be read.
    pub fn search(path: &Path, include_jars: bool, query: &str) -> eyre::Result<RepoBrowseReport> {
        let matches = RepoListOperation::predicate(query);
        let mut path = absolute(path)?;
        if include_jars && Self::is_jar(&path) && !path.is_dir() {
            path.pop();
        }
        let mut jars = include_jars.then(Vec::new);
        let mut folders = Vec::new();
        for entry in
            fs::read_dir(&path).wrap_err_with(|| format!("Cannot browse {}", path.display()))?
        {
            let entry = entry?;
            let name = entry.file_name();
            if name.eq_ignore_ascii_case(".git") || !matches(&name.to_string_lossy()) {
                continue;
            }
            let ty = entry.file_type()?;
            if let Some(files) = &mut jars
                && ty.is_file()
                && Self::is_jar(&entry.path())
            {
                files.push(name.into_string().map_err(|name| {
                    eyre::eyre!("JAR name {name:?} in {} is not UTF-8", path.display())
                })?);
                continue;
            }
            if !(ty.is_dir() || ty.is_symlink() && entry.path().is_dir()) {
                continue;
            }
            let dir = entry.path();
            let name = name.into_string().map_err(|name| {
                eyre::eyre!("Folder name {name:?} in {} is not UTF-8", path.display())
            })?;
            let git_marker = Self::has_git_marker(&dir);
            folders.push(FolderEntry { name, git_marker });
        }
        folders.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.name.clone()));
        if let Some(jars) = &mut jars {
            jars.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
        }
        Ok(RepoBrowseReport {
            git_marker: Self::has_git_marker(&path),
            jars,
            path: path.display().to_string(),
            parent: path.parent().map(|parent| parent.display().to_string()),
            folders,
        })
    }
    fn has_git_marker(path: &Path) -> bool {
        path.join(".git").exists() || (path.join("HEAD").is_file() && path.join("objects").is_dir())
    }

    #[must_use]
    pub fn is_jar(path: &Path) -> bool {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
    }
}
