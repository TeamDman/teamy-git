use super::ReviewedTestFile;
use super::sha256;
use eyre::Context;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Facet)]
struct Catalog {
    schema_version: u32,
    projections: BTreeMap<String, Version>,
}

#[derive(Debug, Facet)]
struct Version {
    minecraft_version: String,
    mod_version: String,
}

/// Strip Windows verbatim path prefixes (`\\?\` and `\\?\UNC\`) for readable display and CLI arguments.
#[must_use]
pub fn strip_windows_verbatim_prefix(raw: &str) -> String {
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        stripped.to_owned()
    } else {
        raw.to_owned()
    }
}

/// Format a path without Windows `\\?\` verbatim prefixes.
#[must_use]
pub fn display_path(path: &Path) -> String {
    strip_windows_verbatim_prefix(&path.to_string_lossy())
}

/// Convert a path into a `PathBuf` without Windows `\\?\` verbatim prefixes.
#[must_use]
pub fn strip_windows_verbatim_path(path: &Path) -> PathBuf {
    PathBuf::from(display_path(path))
}

pub(super) fn read(path: &Path, max: u64) -> eyre::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let file =
        fs::File::open(path).wrap_err_with(|| format!("Cannot open {}", display_path(path)))?;
    ensure!(file.metadata()?.is_file(), "Expected a regular file");
    file.take(max + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= max,
        "File too large to inspect safely"
    );
    Ok(bytes)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Projection {
    pub repo_root: PathBuf,
    pub canonical_repo_root: PathBuf,
    pub root: PathBuf,
    pub canonical_root: PathBuf,
    pub key: String,
    pub file: PathBuf,
    pub lock: String,
    pub source: String,
}

fn parent(path: &Path) -> eyre::Result<&Path> {
    path.parent()
        .ok_or_else(|| eyre!("Missing SFM projection parent"))
}

fn name(path: &Path) -> eyre::Result<&str> {
    path.file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| eyre!("Invalid SFM folder name"))
}

impl Projection {
    /// Derive the containing SFM repository root from a generated projection directory
    /// (`<repo-root>/platform/minecraft/projections/<sfm-ver>/<mc-ver>`).
    ///
    /// # Errors
    /// Rejects directories that do not match the generated SFM projection layout.
    pub fn derive_repo_root(projection_root: &Path) -> eyre::Result<PathBuf> {
        let version = parent(projection_root)?;
        let projections = parent(version)?;
        let minecraft = parent(projections)?;
        let platform = parent(minecraft)?;
        ensure!(
            name(projections)? == "projections"
                && name(minecraft)? == "minecraft"
                && name(platform)? == "platform",
            "Not a generated SFM projection"
        );
        let repo_root = parent(platform)?;
        Ok(strip_windows_verbatim_path(repo_root))
    }

    pub fn inspect(target: &ReviewedTestFile) -> eyre::Result<Self> {
        let relative = Path::new(target.revision.path.as_str());
        ensure!(
            target.folder.is_absolute()
                && relative
                    .components()
                    .all(|part| matches!(part, Component::Normal(_)))
                && !target.revision.path.as_str().contains(':'),
            "A local SFM folder and relative path are required"
        );
        let folder = fs::canonicalize(&target.folder)?;
        let file = fs::canonicalize(folder.join(relative))
            .wrap_err("The reviewed Java file is unavailable")?;
        ensure!(
            file.starts_with(&folder),
            "Test source resolves outside the updated folder"
        );
        let root = file
            .ancestors()
            .find(|dir| file.starts_with(dir.join("src/gametest/java")))
            .ok_or_else(|| eyre!("Expected a file under src/gametest/java"))?;
        let version = parent(root)?;
        let projections = parent(version)?;
        let minecraft = parent(projections)?;
        let platform = parent(minecraft)?;
        let canonical_repo_root = parent(platform)?.to_path_buf();
        let repo_root = Self::derive_repo_root(root)?;
        let key = format!("{}/{}", name(version)?, name(root)?);
        let catalog_path = minecraft.join("projections.json");
        let json = String::from_utf8(read(&catalog_path, 8 * 1024 * 1024)?)?;
        let catalog = facet_json::from_str::<Catalog>(&json)
            .map_err(|e| eyre!("Invalid SFM catalog: {e}"))?;
        ensure!(
            catalog.schema_version == 1,
            "Unsupported SFM catalog version"
        );
        let entry = catalog
            .projections
            .get(&key)
            .ok_or_else(|| eyre!("Projection {key} is not registered"))?;
        let props = String::from_utf8(read(&root.join("gradle.properties"), 256 * 1024)?)?;
        for (property, value) in [
            ("mod_version", &entry.mod_version),
            ("minecraft_version", &entry.minecraft_version),
        ] {
            let values: Vec<_> = props
                .lines()
                .filter_map(|line| line.split_once('='))
                .filter(|(k, _)| k.trim() == property)
                .map(|(_, v)| v.trim())
                .collect();
            ensure!(
                values == [value.as_str()],
                "Projection {key} has a mismatched {property}"
            );
        }
        ensure!(
            name(root)? == format!("mc-{}", entry.minecraft_version)
                && (name(version)? == format!("sfm-{}", entry.mod_version)
                    || name(version)? == "sfm-dev"),
            "Projection key does not match SFM and Minecraft versions"
        );
        let lock = read(&root.join("sfm-toolchain.lock.json"), 16 * 1024 * 1024)?;
        ensure!(!lock.is_empty(), "Missing SFM toolchain lock content");
        let bytes = read(&file, 4 * 1024 * 1024)?;
        Ok(Self {
            repo_root,
            canonical_repo_root,
            root: strip_windows_verbatim_path(root),
            canonical_root: root.to_path_buf(),
            file,
            key,
            lock: sha256(&lock),
            source: sha256(&bytes),
        })
    }
}
