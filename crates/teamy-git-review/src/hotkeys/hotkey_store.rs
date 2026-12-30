use super::ActionInfo;
use super::HotkeyEdit;
use super::HotkeyFile;
use super::HotkeyRegistry;
use crate::paths::AppHome;
use crate::store::AtomicFileWriter;
use crate::store::FileLockGuard;
use crate::store::StoreError;
use eyre::Context;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use sha2::Digest;
use sha2::Sha256;
use std::fs::File;
use std::io::ErrorKind;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;

const MAX_BYTES: u64 = 256 * 1024;
const STALE: &str = "keybindings.json changed on disk. Refresh and retry your edit";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeySource(Option<String>);

impl HotkeySource {
    #[must_use]
    pub fn revision(&self) -> String {
        self.0.as_ref().map_or_else(
            || "missing".to_owned(),
            |s| format!("{:x}", Sha256::digest(s.as_bytes())),
        )
    }

    /// # Errors
    /// Returns parse or binding validation errors without modifying the source.
    pub fn parse(&self) -> eyre::Result<HotkeySnapshot> {
        let registry = if let Some(text) = &self.0 {
            let file = facet_json::from_str::<HotkeyFile>(text.trim_start_matches('\u{feff}'))
                .map_err(|error| eyre!("Invalid keybindings.json: {error}"))?;
            HotkeyRegistry::from_file(file)?
        } else {
            HotkeyRegistry::default()
        };
        Ok(HotkeySnapshot {
            source: self.clone(),
            registry: Arc::new(registry),
        })
    }
}

#[derive(Clone, Debug)]
pub struct HotkeySnapshot {
    pub source: HotkeySource,
    pub registry: Arc<HotkeyRegistry>,
}

impl Default for HotkeySnapshot {
    fn default() -> Self {
        Self {
            source: HotkeySource(None),
            registry: Arc::default(),
        }
    }
}

#[derive(Debug, Facet)]
pub struct HotkeyReport {
    pub path: String,
    pub revision: String,
    pub actions: Vec<ActionInfo>,
}

#[derive(Clone, Debug)]
pub struct HotkeyStore {
    pub path: PathBuf,
}

impl HotkeyStore {
    #[must_use]
    pub fn new(home: &AppHome) -> Self {
        Self {
            path: home.file_path("keybindings.json"),
        }
    }

    /// Reopen by name on each sample to catch editor rename-and-replace, including
    /// same-size writes with the same modification time. Do not parse idle samples.
    /// # Errors
    /// Reports I/O errors, non-UTF-8 content, or excessively large input.
    pub fn read(&self) -> eyre::Result<HotkeySource> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(HotkeySource(None)),
            Err(e) => return Err(e).wrap_err("Cannot open keybindings.json"),
        };
        let mut text = String::new();
        let count = file
            .take(MAX_BYTES + 1)
            .read_to_string(&mut text)
            .wrap_err("Cannot read keybindings.json")?;
        ensure!(
            count as u64 <= MAX_BYTES,
            "keybindings.json exceeds 256 KiB"
        );
        Ok(HotkeySource(Some(text)))
    }

    /// # Errors
    /// Reports I/O and validation failures.
    pub fn load(&self) -> eyre::Result<HotkeySnapshot> {
        self.read()?.parse()
    }

    #[must_use]
    pub fn report(&self, snapshot: &HotkeySnapshot) -> HotkeyReport {
        HotkeyReport {
            path: self.path.display().to_string(),
            revision: snapshot.source.revision(),
            actions: snapshot.registry.actions(),
        }
    }

    /// CLI operations merge onto the newest valid file under the same lock as GUI writes.
    /// GUI operations and conditional CLI updates also require their starting revision.
    /// # Errors
    /// Returns stale revision, parse, conflict and atomic write errors. Invalid inputs
    /// are never "repaired" by blindly replacing the file.
    pub fn apply(&self, edit: HotkeyEdit, expected: Option<&str>) -> eyre::Result<HotkeySnapshot> {
        let _guard = FileLockGuard::acquire_exclusive(&self.path.with_extension("lock"))?;
        let source = self.read()?;
        if let Some(expected) = expected {
            ensure!(source.revision() == expected, "{STALE}");
        }
        let updated = source.parse()?.registry.edited(edit)?;
        let mut json = facet_json::to_string_pretty(&updated.file()).map_err(|e| eyre!("{e}"))?;
        json.push('\n');
        ensure!(
            json.len() as u64 <= MAX_BYTES,
            "keybindings.json would exceed 256 KiB"
        );
        AtomicFileWriter::replace_checked(&self.path, json.as_bytes(), || {
            if self.read().map_err(StoreError::invalid)? != source {
                return Err(StoreError::invalid(STALE));
            }
            Ok(())
        })?;
        Ok(HotkeySnapshot {
            source: HotkeySource(Some(json)),
            registry: Arc::new(updated),
        })
    }
}
