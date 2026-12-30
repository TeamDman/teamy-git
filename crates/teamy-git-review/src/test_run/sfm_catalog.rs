use super::TestCase;
use super::sfm_projection::Projection;
use super::sfm_projection::read;
use super::sfm_projection::strip_windows_verbatim_path;
use eyre::Context;
use eyre::ensure;
use eyre::eyre;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::env;
use std::fs;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use tempfile::tempdir;

/// Locate an installed `sfm` executable on an absolute `PATH` entry outside the reviewed checkout.
///
/// # Errors
/// Returns an error if no installed `sfm` binary is found on `PATH`.
pub fn sfm_executable(checkout_root: &Path) -> eyre::Result<PathBuf> {
    let name = if cfg!(windows) { "sfm.exe" } else { "sfm" };
    let canonical_checkout = fs::canonicalize(checkout_root).ok();
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|dir| dir.is_absolute())
        .filter_map(|dir| fs::canonicalize(dir.join(name)).ok())
        .find(|candidate| {
            candidate.is_file()
                && canonical_checkout
                    .as_ref()
                    .is_none_or(|root| !candidate.starts_with(root))
        })
        .map(|candidate| strip_windows_verbatim_path(&candidate))
        .ok_or_else(|| eyre!("Install the SFM CLI ({name}) on PATH to discover and run GameTests"))
}

/// Invoke read-only `sfm project-catalog --project-root <root> --category game-test`.
pub(super) fn catalog(program: &Path, project_root: &Path) -> eyre::Result<String> {
    let scratch = tempdir()?;
    let out = scratch.path().join("catalog.txt");
    let err = scratch.path().join("catalog.stderr.txt");
    let mut command = Command::new(program);
    command
        .current_dir(scratch.path())
        .arg("--log-file")
        .arg(scratch.path().join("catalog.ndjson"))
        .args(["--log-filter", "error", "project-catalog", "--project-root"])
        .arg(project_root)
        .args(["--category", "game-test"])
        .stdin(Stdio::null())
        .stdout(fs::File::create(&out)?)
        .stderr(fs::File::create(&err)?);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let status = command
        .status()
        .wrap_err("Could not start SFM project-catalog")?;
    if !status.success() {
        let stderr_bytes = read(&err, 256 * 1024).unwrap_or_default();
        let stderr = String::from_utf8_lossy(&stderr_bytes);
        let detail = stderr.trim();
        if detail.is_empty() {
            eyre::bail!(
                "SFM project-catalog failed ({status}). Verify the generated project and the installed SFM CLI"
            );
        }
        eyre::bail!("SFM project-catalog failed ({status}): {detail}");
    }
    Ok(String::from_utf8(read(&out, 8 * 1024 * 1024)?)?)
}

fn exact_id(name: &str) -> Option<String> {
    let bare = name
        .trim()
        .strip_prefix("sfm:")
        .unwrap_or_else(|| name.trim());
    (!bare.is_empty()
        && bare
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'))
    .then(|| format!("sfm:{bare}"))
}

/// SFM logs a generator's simple class name before emitting its definitions.
/// Retain the most recent contiguous block only.
fn generated_ids(log: &str, class: &str) -> BTreeSet<String> {
    let mut active = false;
    let mut ids = BTreeSet::new();
    for line in log.lines() {
        if let Some((_, name)) = line.split_once("Invoking SFM game test generator: ") {
            active = name.trim() == class;
            if active {
                ids.clear();
            }
        } else if active {
            if let Some((_, name)) = line.split_once("Generated SFM game test: ")
                && let Some(id) = exact_id(name)
            {
                ids.insert(id);
            } else {
                active = false;
            }
        }
    }
    ids
}

#[derive(Debug, Default)]
pub(super) struct Evidence {
    pub entries: Vec<String>,
    pub tests: Vec<TestCase>,
    pub logs: Vec<String>,
}

pub(super) fn evidence(project: &Projection, catalog: &str) -> eyre::Result<Evidence> {
    let mut classes = BTreeMap::new();
    let mut entries = Vec::new();
    let mut tests = BTreeMap::new();
    let mut logs = BTreeSet::new();
    let mut generators = Vec::new();
    for line in catalog.lines().filter(|line| !line.trim().is_empty()) {
        let fields = line.splitn(3, "  ").collect::<Vec<_>>();
        ensure!(fields.len() == 3, "Unsupported SFM project-catalog record");
        let (location, number) = fields[2]
            .rsplit_once(':')
            .ok_or_else(|| eyre!("Missing SFM source location"))?;
        ensure!(number.parse::<usize>()? > 0, "Invalid catalog line");
        let dynamic = fields[0].ends_with(" dynamic");
        let class = fields[1].rsplit('.').next().unwrap_or_default();
        if dynamic {
            *classes.entry(class).or_insert(0_usize) += 1;
        }
        let path = Path::new(location);
        if path.file_name() != project.file.file_name()
            || fs::canonicalize(path).ok().as_ref() != Some(&project.file)
        {
            continue;
        }
        if dynamic {
            ensure!(
                fields[0] == format!("dynamic:{} dynamic", fields[1]),
                "Invalid dynamic catalog ID"
            );
            entries.push(format!("dynamic:{}", fields[1]));
            generators.push(class);
        } else {
            let id =
                exact_id(fields[0]).ok_or_else(|| eyre!("Unsupported static test identifier"))?;
            entries.push(id.clone());
            tests.insert(id, "SFM static catalog".to_owned());
        }
    }
    ensure!(
        !entries.is_empty(),
        "SFM did not register a test or generator for this exact file"
    );
    for class in generators {
        ensure!(
            classes.get(class) == Some(&1),
            "Ambiguous generator name {class} in this projection"
        );
        for relative in [
            "runGameTest/logs/latest.log",
            "runClientPuppet/logs/latest.log",
        ] {
            let Ok(path) = fs::canonicalize(project.canonical_root.join(relative)) else {
                continue;
            };
            if !path.starts_with(&project.canonical_root) {
                continue;
            }
            let Ok(bytes) = read(&path, 16 * 1024 * 1024) else {
                continue;
            };
            let ids = generated_ids(&String::from_utf8_lossy(&bytes), class);
            if !ids.is_empty() {
                logs.insert(relative.to_owned());
                for id in ids {
                    tests.insert(id, format!("Historical generator output · {relative}"));
                }
                break;
            }
        }
    }
    Ok(Evidence {
        entries,
        tests: tests
            .into_iter()
            .map(|(id, evidence)| TestCase { id, evidence })
            .collect(),
        logs: logs.into_iter().collect(),
    })
}
