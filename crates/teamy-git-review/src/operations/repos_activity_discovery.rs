use super::RepoActivityDiscoverySource;
use eyre::Context;
use eyre::bail;
use eyre::ensure;
use std::collections::BTreeMap;
use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::Read;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;
use std::thread;
use std::time::Duration;
use teamy_cancellation::CancellationScope;
use teamy_git_projects::DiscoveredProject;
use teamy_git_projects::ProjectQuery;
use teamy_git_projects::SourceSelection;
use teamy_git_projects::normalized_metadata_path;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Directory segments skipped during both MFT parsing and explicit-root walks.
const NOISE_SEGMENTS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".cargo",
    "cargotargets",
    ".rustup",
    "$recycle.bin",
    "system volume information",
];

/// Discovers deduplicated local Git checkout roots via `teamy-mft`,
/// `locate-git-projects-on-my-computer` fallback, or explicit `--root` scans.
#[derive(Debug)]
pub struct ReposActivityDiscovery;

impl ReposActivityDiscovery {
    /// Discover local Git checkouts using explicit roots when supplied, or `teamy-mft`
    /// with graceful fallback to `locate-git-projects-on-my-computer`.
    ///
    /// # Errors
    /// Fails on invalid roots, cancellation, or when no indexed discovery backend is available.
    pub fn discover(
        roots: &[PathBuf],
        drive: Option<&str>,
        cancel: &CancellationScope,
    ) -> eyre::Result<(RepoActivityDiscoverySource, Vec<PathBuf>)> {
        if !roots.is_empty() {
            let candidates = Self::walk_explicit_roots(roots, cancel)?;
            let canonical = Self::canonicalize_and_deduplicate(candidates, cancel)?;
            return Ok((RepoActivityDiscoverySource::ExplicitRoots, canonical));
        }

        let cargo_home = SourceSelection::resolve(None, false)
            .ok()
            .map(|selection| selection.cargo_home);

        match Self::discover_via_teamy_mft(drive, cargo_home.as_deref(), cancel) {
            Ok(candidates) => {
                let canonical = Self::canonicalize_and_deduplicate(candidates, cancel)?;
                Ok((RepoActivityDiscoverySource::TeamyMft, canonical))
            }
            Err(mft_error) => {
                cancel.bail_if_cancelled()?;
                if drive.is_some() {
                    return Err(mft_error);
                }
                tracing::debug!(
                    error = %mft_error,
                    "teamy-mft discovery unavailable; attempting locate-git-projects-on-my-computer fallback"
                );
                match Self::discover_via_locate_projects(cargo_home.as_deref(), cancel) {
                    Ok(candidates) => {
                        let canonical = Self::canonicalize_and_deduplicate(candidates, cancel)?;
                        Ok((RepoActivityDiscoverySource::LocateGitProjects, canonical))
                    }
                    Err(locate_error) => {
                        cancel.bail_if_cancelled()?;
                        bail!(
                            "Failed to discover local Git repositories via `teamy-mft` ({mft_error}) \
                             and fallback `locate-git-projects-on-my-computer` ({locate_error}). \
                             Pass `--root <DIR>` to scan explicit directories directly."
                        );
                    }
                }
            }
        }
    }

    /// Parse newline-delimited `.git` entries from `teamy-mft query` (`<path>`) or
    /// `teamy-mft query-batch --output-format text` (`<needle_index>\t<path>`),
    /// filtering out noise paths and lexically deduplicating checkout roots.
    #[must_use]
    pub fn parse_mft_lines(raw: &str, excluded_cargo_home: Option<&Path>) -> Vec<PathBuf> {
        let mut unique = BTreeMap::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let path_text = Self::strip_batch_prefix(trimmed);
            let marker_path = Path::new(path_text);
            if !marker_path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(".git"))
            {
                continue;
            }
            let Some(checkout_root) = marker_path.parent() else {
                continue;
            };
            if checkout_root.as_os_str().is_empty()
                || Self::is_noise_checkout(checkout_root, excluded_cargo_home)
            {
                continue;
            }
            let key = normalized_metadata_path(checkout_root);
            unique
                .entry(key)
                .or_insert_with(|| checkout_root.to_path_buf());
        }
        unique.into_values().collect()
    }

    /// Parse JSON output from `locate-git-projects-on-my-computer --output-format json`,
    /// filtering out noise paths and lexically deduplicating checkout roots.
    ///
    /// # Errors
    /// Returns an error if the JSON payload cannot be decoded.
    pub fn parse_locate_json(
        raw: &str,
        excluded_cargo_home: Option<&Path>,
    ) -> eyre::Result<Vec<PathBuf>> {
        let entries: Vec<DiscoveredProject> = facet_json::from_str(raw)
            .map_err(|error| eyre::eyre!("invalid locate-git-projects JSON output: {error}"))?;
        let mut unique = BTreeMap::new();
        for entry in entries {
            let checkout_root = Path::new(&entry.path_on_disk);
            if checkout_root.as_os_str().is_empty()
                || Self::is_noise_checkout(checkout_root, excluded_cargo_home)
            {
                continue;
            }
            let key = normalized_metadata_path(checkout_root);
            unique
                .entry(key)
                .or_insert_with(|| checkout_root.to_path_buf());
        }
        Ok(unique.into_values().collect())
    }

    fn strip_batch_prefix(line: &str) -> &str {
        if let Some((prefix, rest)) = line.split_once('\t')
            && !prefix.is_empty()
            && prefix.bytes().all(|byte| byte.is_ascii_digit())
        {
            return rest.trim();
        }
        line
    }

    /// Return true when a candidate checkout root resides under a skipped build, cache,
    /// package, or nested `.git` directory.
    #[must_use]
    pub fn is_noise_checkout(checkout_root: &Path, excluded_cargo_home: Option<&Path>) -> bool {
        if let Some(cargo_home) = excluded_cargo_home {
            let normalized_root = normalized_metadata_path(checkout_root);
            let normalized_cargo = normalized_metadata_path(cargo_home);
            if normalized_root == normalized_cargo
                || normalized_root
                    .strip_prefix(&normalized_cargo)
                    .is_some_and(|rest| rest.starts_with('/'))
            {
                return true;
            }
        }
        let raw = checkout_root.to_string_lossy();
        for segment in raw.split(['\\', '/']) {
            if segment.is_empty() {
                continue;
            }
            if NOISE_SEGMENTS
                .iter()
                .any(|noise| segment.eq_ignore_ascii_case(noise))
            {
                return true;
            }
        }
        checkout_root.components().any(|component| {
            let Component::Normal(part) = component else {
                return false;
            };
            part.to_str().is_some_and(|name| {
                NOISE_SEGMENTS
                    .iter()
                    .any(|noise| name.eq_ignore_ascii_case(noise))
            })
        })
    }

    fn discover_via_teamy_mft(
        drive: Option<&str>,
        cargo_home: Option<&Path>,
        cancel: &CancellationScope,
    ) -> eyre::Result<Vec<PathBuf>> {
        let executable = Self::find_executable_on_path("teamy-mft").ok_or_else(|| {
            eyre::eyre!(
                "`teamy-mft` is unavailable on PATH. Pass `--root <DIR>` for a direct scan."
            )
        })?;
        let mut command = Command::new(executable);
        command.args([
            "query",
            "--no-daemon",
            "--density",
            "lines",
            "--output-format",
            "text",
        ]);
        if let Some(pattern) = drive.map(str::trim).filter(|pattern| !pattern.is_empty()) {
            command.args(["--drive-letter-pattern", pattern]);
        }
        command.arg("<.git>");

        let output = Self::run_cancellable_command(&mut command, cancel)
            .wrap_err("running `teamy-mft query`")?;
        ensure!(
            output.status.success(),
            "`teamy-mft query` failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
        let stdout =
            String::from_utf8(output.stdout).wrap_err("`teamy-mft query` emitted invalid UTF-8")?;
        Ok(Self::parse_mft_lines(&stdout, cargo_home))
    }

    fn discover_via_locate_projects(
        cargo_home: Option<&Path>,
        cancel: &CancellationScope,
    ) -> eyre::Result<Vec<PathBuf>> {
        let executable = Self::find_executable_on_path("locate-git-projects-on-my-computer")
            .ok_or_else(|| {
                eyre::eyre!("`locate-git-projects-on-my-computer` is unavailable on PATH")
            })?;
        let mut command = Command::new(executable);
        command.args(["--output-format", "json"]);

        let output = Self::run_cancellable_command(&mut command, cancel)
            .wrap_err("running `locate-git-projects-on-my-computer`")?;
        ensure!(
            output.status.success(),
            "`locate-git-projects-on-my-computer` failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
        let stdout = String::from_utf8(output.stdout)
            .wrap_err("`locate-git-projects-on-my-computer` emitted invalid UTF-8")?;
        Self::parse_locate_json(&stdout, cargo_home)
    }

    fn find_executable_on_path(stem: &str) -> Option<PathBuf> {
        let program = format!("{stem}{}", env::consts::EXE_SUFFIX);
        env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(&program))
            .find(|candidate| candidate.is_file())
    }

    fn run_cancellable_command(
        command: &mut Command,
        cancel: &CancellationScope,
    ) -> eyre::Result<Output> {
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = command.spawn()?;
        let mut stdout_pipe = child
            .stdout
            .take()
            .ok_or_else(|| eyre::eyre!("missing piped stdout handle"))?;
        let mut stderr_pipe = child
            .stderr
            .take()
            .ok_or_else(|| eyre::eyre!("missing piped stderr handle"))?;

        let stdout_reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stdout_pipe.read_to_end(&mut bytes);
            bytes
        });
        let stderr_reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stderr_pipe.read_to_end(&mut bytes);
            bytes
        });

        let status = loop {
            if cancel.is_cancelled() {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            if let Some(status) = child.try_wait()? {
                break Some(status);
            }
            thread::sleep(Duration::from_millis(25));
        };

        let stdout = stdout_reader.join().unwrap_or_default();
        let stderr = stderr_reader.join().unwrap_or_default();
        cancel.bail_if_cancelled()?;
        let status = status.ok_or_else(|| eyre::eyre!("command cancelled before exit"))?;
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    }

    fn walk_explicit_roots(
        roots: &[PathBuf],
        cancel: &CancellationScope,
    ) -> eyre::Result<Vec<PathBuf>> {
        let mut stack = Vec::new();
        for root in roots {
            ProjectQuery::validate_root(root)?;
            stack.push((path::absolute(root)?, true));
        }
        let mut visited = HashSet::new();
        let mut checkouts = Vec::new();

        while let Some((dir, is_root)) = stack.pop() {
            cancel.bail_if_cancelled()?;
            if !visited.insert(normalized_metadata_path(&dir)) {
                continue;
            }
            let entries = match fs::read_dir(&dir) {
                Ok(entries) => entries,
                Err(error) if is_root => {
                    return Err(error).wrap_err_with(|| format!("reading root {}", dir.display()));
                }
                Err(error) => {
                    tracing::debug!(error = %error, dir = %dir.display(), "skipping unreadable directory");
                    continue;
                }
            };
            for entry in entries.flatten() {
                cancel.bail_if_cancelled()?;
                let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                    continue;
                };
                if Self::is_link(&meta) {
                    continue;
                }
                let name = entry.file_name();
                let Some(name_str) = name.to_str() else {
                    continue;
                };
                if name_str.eq_ignore_ascii_case(".git") {
                    if meta.is_dir() || meta.is_file() {
                        checkouts.push(dir.clone());
                    }
                    // Never descend into `.git/` internals.
                    continue;
                }
                if meta.is_dir()
                    && !NOISE_SEGMENTS
                        .iter()
                        .any(|noise| name_str.eq_ignore_ascii_case(noise))
                {
                    stack.push((entry.path(), false));
                }
            }
        }
        Ok(checkouts)
    }

    fn canonicalize_and_deduplicate(
        candidates: Vec<PathBuf>,
        cancel: &CancellationScope,
    ) -> eyre::Result<Vec<PathBuf>> {
        let mut unique = BTreeMap::new();
        for candidate in candidates {
            cancel.bail_if_cancelled()?;
            let git_marker = candidate.join(".git");
            let Ok(marker_meta) = fs::symlink_metadata(&git_marker) else {
                // Stale MFT entries or non-Git Cargo projects are silently skipped.
                continue;
            };
            if Self::is_link(&marker_meta) || (!marker_meta.is_dir() && !marker_meta.is_file()) {
                continue;
            }
            let Ok(canonical) = fs::canonicalize(&candidate) else {
                continue;
            };
            let clean = Self::strip_verbatim_prefix(canonical);
            let key = normalized_metadata_path(&clean);
            unique.entry(key).or_insert(clean);
        }
        Ok(unique.into_values().collect())
    }

    #[must_use]
    pub(crate) fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
        #[cfg(windows)]
        {
            let text = path.to_string_lossy();
            if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
                return PathBuf::from(format!(r"\\{unc}"));
            }
            if let Some(rest) = text.strip_prefix(r"\\?\") {
                return PathBuf::from(rest);
            }
        }
        path
    }

    fn is_link(meta: &fs::Metadata) -> bool {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            meta.file_attributes() & 0x400 != 0
        }
        #[cfg(not(windows))]
        {
            meta.is_symlink()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_query_and_query_batch_lines_while_filtering_noise_and_deduplicating() {
        let sample = [
            r"C:\Work\Repos\sample-app\.git",
            r"0	C:\Work\Repos\sample-app\.git",
            r"C:\Work\Repos\sample-app-wt\.git",
            r"C:\Work\Repos\sample-app\.git\modules\sub\.git",
            r"C:\Work\Repos\sample-app\.git\worktrees\wt\.git",
            r"C:\Work\Repos\web\node_modules\pkg\.git",
            r"C:\Work\Repos\app\target\debug\build\dep\.git",
            r"C:\CargoTargets\sample-app--0123456789abcdef\debug\build\dep\.git",
            r"C:\Users\dev\.cargo\git\checkouts\crate\.git",
            r"C:\Users\dev\.rustup\toolchains\nightly\lib\rustlib\.git",
            r"C:\Work\Repos\sample-app\README.md",
            "",
        ]
        .join("\n");

        let parsed =
            ReposActivityDiscovery::parse_mft_lines(&sample, Some(Path::new(r"C:\CustomCargo")));
        let rendered: Vec<String> = parsed
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            rendered,
            vec![
                r"C:\Work\Repos\sample-app".to_owned(),
                r"C:\Work\Repos\sample-app-wt".to_owned(),
            ]
        );
    }

    #[test]
    fn excludes_custom_cargo_home_during_mft_parsing() {
        let sample = [
            r"C:\CustomCargoHome\git\checkouts\dep\.git",
            r"C:\Work\Repos\real-project\.git",
        ]
        .join("\n");
        let parsed = ReposActivityDiscovery::parse_mft_lines(
            &sample,
            Some(Path::new(r"C:\CustomCargoHome")),
        );
        assert_eq!(parsed, vec![PathBuf::from(r"C:\Work\Repos\real-project")]);
    }

    #[test]
    fn parses_locate_json_and_filters_noise_paths() {
        let json = r#"[
            {"path_on_disk": "C:\\Work\\Repos\\alpha", "names": ["alpha"], "outlinks": [], "authors": []},
            {"path_on_disk": "C:\\Work\\Repos\\alpha\\node_modules\\beta", "names": ["beta"], "outlinks": [], "authors": []},
            {"path_on_disk": "C:\\CargoTargets\\alpha--1234", "names": ["alpha"], "outlinks": [], "authors": []},
            {"path_on_disk": "C:\\Work\\Repos\\alpha", "names": ["alpha"], "outlinks": [], "authors": []}
        ]"#;
        let parsed = ReposActivityDiscovery::parse_locate_json(json, None).unwrap();
        assert_eq!(parsed, vec![PathBuf::from(r"C:\Work\Repos\alpha")]);
    }
}
