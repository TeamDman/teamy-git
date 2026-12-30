use super::TestCase;
use super::sfm_projection::Projection;
use super::sfm_projection::read;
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

/// Never execute a binary supplied by the reviewed tree.
/// # Errors
/// Returns an error if there is no installed SFM binary on an absolute PATH entry.
pub fn sfm_executable(root: &Path) -> eyre::Result<PathBuf> {
    let name = if cfg!(windows) { "sfm.exe" } else { "sfm" };
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|dir| dir.is_absolute())
        .filter_map(|dir| fs::canonicalize(dir.join(name)).ok())
        .find(|candidate| candidate.is_file() && !candidate.starts_with(root))
        .ok_or_else(|| eyre!("Install the SFM CLI ({name}) on PATH to inspect this projection"))
}

/// Only the standalone, read-only source catalog is invoked. The launcher,
/// build, client action and container commands are never used for discovery.
pub(super) fn catalog(root: &Path) -> eyre::Result<String> {
    let checkout = root
        .ancestors()
        .nth(5)
        .ok_or_else(|| eyre!("Invalid projection root"))?;
    let program = sfm_executable(checkout)?;
    let scratch = tempdir()?;
    let out = scratch.path().join("catalog.txt");
    let mut command = Command::new(program);
    command
        .current_dir(scratch.path())
        .arg("--log-file")
        .arg(scratch.path().join("catalog.ndjson"))
        .args(["--log-filter", "error", "project-catalog", "--project-root"])
        .arg(root)
        .args(["--category", "game-test"])
        .stdin(Stdio::null())
        .stdout(fs::File::create(&out)?)
        .stderr(Stdio::null());
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let status = command
        .status()
        .wrap_err("Could not start SFM project-catalog")?;
    ensure!(
        status.success(),
        "SFM project-catalog failed ({status}). Verify the generated project and the installed SFM CLI"
    );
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
/// Retain the most recent contiguous block only. Never infer a test name from a filename.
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
            let Ok(path) = fs::canonicalize(project.root.join(relative)) else {
                continue;
            };
            if !path.starts_with(&project.root) {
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
