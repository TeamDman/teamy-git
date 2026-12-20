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
    /// Drive roots for the Windows picker. The mask requires no filesystem
    /// calls on removable drives or mapped shares.
    #[cfg(windows)]
    #[must_use]
    pub fn drive_roots() -> Vec<String> {
        use windows::Win32::Storage::FileSystem::GetLogicalDrives;
        // SAFETY: This query takes no pointers and returns a bit mask by value.
        let mask = unsafe { GetLogicalDrives() };
        (b'A'..=b'Z')
            .filter(|letter| mask & (1 << (letter - b'A')) != 0)
            .map(|letter| format!("{}:\\", char::from(letter)))
            .collect()
    }

    #[cfg(not(windows))]
    #[must_use]
    pub fn drive_roots() -> Vec<String> {
        Vec::new()
    }

    /// Accept Explorer's "Copy as path" and interpret a bare drive as its root,
    /// independent of Windows' per-drive working directories.
    #[must_use]
    pub fn input_path(input: &str) -> String {
        #[cfg(windows)]
        {
            let value = input.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            if let [letter, b':'] = value.as_bytes()
                && letter.is_ascii_alphabetic()
            {
                return format!("{}:\\", char::from(letter.to_ascii_uppercase()));
            }
            value.to_owned()
        }
        #[cfg(not(windows))]
        input.to_owned()
    }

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
        let mut path = match path.to_str() {
            Some(raw) => absolute(Self::input_path(raw))?,
            None => absolute(path)?,
        };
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
            drives: Self::drive_roots(),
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

#[cfg(windows)]
#[test]
fn drive_roots_are_absolute_and_explorer_paths_keep_their_names() {
    let drives = RepoBrowseOperation::drive_roots();
    assert!((1..=26).contains(&drives.len()));
    assert!(drives.windows(2).all(|pair| pair[0] < pair[1]));
    for drive in drives {
        let root = Path::new(&drive);
        assert!(root.is_absolute() && root.parent().is_none());
        assert_eq!(
            RepoBrowseOperation::input_path(&drive[..2].to_lowercase()),
            drive
        );
    }
    for (raw, expected) in [
        (r#"  "D:\Folder A\ö" "#, r"D:\Folder A\ö"),
        (r#""\\files\projects\sample""#, r"\\files\projects\sample"),
        ("d:", r"D:\"),
        (r"D:project", r"D:project"),
        (r"E:\Program Files", r"E:\Program Files"),
    ] {
        assert_eq!(RepoBrowseOperation::input_path(raw), expected);
    }
}
