use facet::Facet;

/// Summary emitted after scaffolding a repository with `teamy-git init`.
#[derive(Facet, Debug, Clone, PartialEq, Eq)]
pub struct InitReport {
    /// Template source directory path.
    pub source: String,
    /// Scaffolded destination directory path.
    pub destination: String,
    /// Count of newly copied files.
    pub copied_files: usize,
    /// Count of existing files overwritten via `--force`.
    pub overwritten_files: usize,
    /// Count of excluded or preserved files skipped.
    pub skipped_files: usize,
    /// Count of newly created directories.
    pub created_directories: usize,
}
