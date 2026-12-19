use super::FolderEntry;
use super::RepoBrowseReport;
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
        let path = absolute(path)?;
        let mut folders = Vec::new();
        for entry in
            fs::read_dir(&path).wrap_err_with(|| format!("Cannot browse {}", path.display()))?
        {
            let entry = entry?;
            let ty = entry.file_type()?;
            if !(ty.is_dir() || ty.is_symlink() && entry.path().is_dir()) {
                continue;
            }
            if entry.file_name().eq_ignore_ascii_case(".git") {
                continue;
            }
            let dir = entry.path();
            let name = entry.file_name().into_string().map_err(|name| {
                eyre::eyre!("Folder name {name:?} in {} is not UTF-8", path.display())
            })?;
            let git_marker = dir.join(".git").exists()
                || (dir.join("HEAD").is_file() && dir.join("objects").is_dir());
            folders.push(FolderEntry { name, git_marker });
        }
        folders.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.name.clone()));
        Ok(RepoBrowseReport {
            path: path.display().to_string(),
            parent: path.parent().map(|parent| parent.display().to_string()),
            folders,
        })
    }
}
