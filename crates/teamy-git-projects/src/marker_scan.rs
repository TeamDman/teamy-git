use crate::MarkerGroup;
use crate::ProjectQuery;
use crate::normalized_metadata_path;
use eyre::Context;
use std::collections::BTreeMap;
use std::collections::HashSet;
use std::env;
use std::fs;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::path::{self};
use std::process::Command;
use teamy_cancellation::CancellationScope;

impl ProjectQuery {
    /// List .git marker parents without opening repositories. Stale indexed
    /// candidates are checked when the user picks a checkout for a review.
    /// # Errors
    /// Propagates cancellation, root validation and published index errors.
    pub fn checkout_paths(&self, cancel: &CancellationScope) -> eyre::Result<Vec<String>> {
        cancel.bail_if_cancelled()?;
        let paths = if self.roots.is_empty() {
            Self::indexed_markers(cancel, "<.git>")?
        } else {
            self.walk_markers(cancel)?
        };
        let mut repos = BTreeMap::new();
        for marker in paths {
            cancel.bail_if_cancelled()?;
            if marker
                .file_name()
                .is_none_or(|name| !name.eq_ignore_ascii_case(".git"))
                || !self.selection.accepts_indexed_path(&marker)
            {
                continue;
            }
            if let Some(dir) = marker.parent() {
                repos
                    .entry(normalized_metadata_path(dir))
                    .or_insert_with(|| dir.to_string_lossy().into_owned());
            }
        }
        Ok(repos.into_values().collect())
    }

    /// The command's line format is a single absolute path per row when
    /// redirected. --no-daemon reads already published indexes only.
    pub(crate) fn indexed_markers(
        cancel: &CancellationScope,
        pattern: &str,
    ) -> eyre::Result<Vec<PathBuf>> {
        let program = format!("teamy-mft{}", env::consts::EXE_SUFFIX);
        let executable = env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .filter(|path| path.is_absolute())
            .map(|path| path.join(&program))
            .find(|candidate| candidate.is_file())
            .ok_or_else(|| {
                eyre::eyre!("teamy-mft is unavailable on PATH. Provide --root for a direct scan.")
            })?;
        let mut command = Command::new(executable);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let output = command
            .args(["query", "--no-daemon", "--density", "lines", pattern])
            .output()
            .wrap_err("reading the published Teamy MFT index")?;
        cancel.bail_if_cancelled()?;
        eyre::ensure!(
            output.status.success(),
            "Teamy MFT query failed ({}). Use --root for a direct scan. {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
        let paths =
            String::from_utf8(output.stdout).wrap_err("Teamy MFT returned invalid UTF-8")?;
        let mut markers = Vec::new();
        for row in paths.lines().filter(|row| !row.is_empty()) {
            let path = PathBuf::from(row);
            eyre::ensure!(
                path.is_absolute(),
                "Teamy MFT returned an unexpected path format"
            );
            markers.push(path);
        }
        Ok(markers)
    }

    /// # Errors
    /// Rejects missing directories, links and junctions. Does not descend into the root.
    pub fn validate_root(path: &Path) -> eyre::Result<()> {
        eyre::ensure!(!path.as_os_str().is_empty(), "empty project root");
        let meta = fs::symlink_metadata(path)
            .wrap_err_with(|| format!("reading root {}", path.display()))?;
        eyre::ensure!(
            meta.is_dir() && !MarkerGroup::is_link(&meta),
            "expected a directory without a link or junction at {}",
            path.display()
        );
        Ok(())
    }

    pub(crate) fn walk_markers(&self, cancel: &CancellationScope) -> eyre::Result<Vec<PathBuf>> {
        let mut stack = Vec::new();
        for root in &self.roots {
            Self::validate_root(root)?;
            stack.push((path::absolute(root)?, true));
        }
        let mut visited = HashSet::new();
        let mut markers = Vec::new();
        while let Some((dir, is_root)) = stack.pop() {
            cancel.bail_if_cancelled()?;
            if !self.selection.accepts_indexed_path(&dir)
                || !visited.insert(normalized_metadata_path(&dir))
            {
                continue;
            }
            let entries = match fs::read_dir(&dir) {
                Ok(entries) => entries,
                Err(e) if is_root => {
                    return Err(e).wrap_err_with(|| format!("reading root {}", dir.display()));
                }
                Err(e) => {
                    tracing::debug!(error=%e,"skipping unreadable project directory");
                    continue;
                }
            };
            for entry in entries.flatten() {
                cancel.bail_if_cancelled()?;
                let Ok(meta) = entry.metadata() else { continue };
                if MarkerGroup::is_link(&meta) {
                    continue;
                }
                let name = entry.file_name();
                if name.eq_ignore_ascii_case(".git")
                    || (meta.is_file() && name.eq_ignore_ascii_case("Cargo.toml"))
                {
                    markers.push(entry.path());
                } else if meta.is_dir()
                    && !name.eq_ignore_ascii_case("node_modules")
                    && !(name.eq_ignore_ascii_case("target")
                        && entry.path().join("CACHEDIR.TAG").is_file())
                {
                    stack.push((entry.path(), false));
                }
            }
        }
        Ok(markers)
    }
}
