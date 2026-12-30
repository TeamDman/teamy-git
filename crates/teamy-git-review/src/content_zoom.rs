//! A user preference shared by all review tabs, never part of the pinned view.
use crate::paths::AppHome;
use crate::store::AtomicFileWriter;
use crate::store::FileLockGuard;
use crate::store::StoreError;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use std::fs;
use std::io::ErrorKind;
use std::io::Read;

pub const DEFAULT_FONT_SIZE: u8 = 15;
pub const MIN_FONT_SIZE: u8 = 8;
pub const MAX_FONT_SIZE: u8 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomChange {
    Step(i16),
    Set(u8),
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Facet)]
#[facet(deny_unknown_fields)]
pub struct ContentZoom {
    pub schema_version: u32,
    pub font_size: u8,
}

impl Default for ContentZoom {
    fn default() -> Self {
        Self {
            schema_version: 1,
            font_size: DEFAULT_FONT_SIZE,
        }
    }
}

impl ContentZoom {
    const FILE: &str = "reader.json";

    #[must_use]
    pub fn changed(self, change: ZoomChange) -> Self {
        let value = match change {
            ZoomChange::Step(step) => i16::from(self.font_size).saturating_add(step),
            ZoomChange::Set(size) => i16::from(size),
            ZoomChange::Reset => i16::from(DEFAULT_FONT_SIZE),
        };
        let size = value.clamp(i16::from(MIN_FONT_SIZE), i16::from(MAX_FONT_SIZE));
        Self {
            font_size: u8::try_from(size).unwrap_or(DEFAULT_FONT_SIZE),
            ..self
        }
    }

    /// # Errors
    /// Reports I/O errors and invalid preferences, leaving them untouched.
    pub fn load(home: &AppHome) -> eyre::Result<Self> {
        let file = match fs::File::open(home.file_path(Self::FILE)) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error.into()),
        };
        let mut json = String::new();
        file.take(4097).read_to_string(&mut json)?;
        ensure!(json.len() <= 4096, "reader.json exceeds 4 KiB");
        let prefs = facet_json::from_str::<Self>(json.trim_start_matches('\u{feff}'))
            .map_err(|error| eyre!("Invalid reader.json: {error}"))?;
        ensure!(prefs.schema_version == 1, "Unsupported reader.json version");
        ensure!(
            (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&prefs.font_size),
            "Invalid font_size in reader.json"
        );
        Ok(prefs)
    }

    /// # Errors
    /// Reports validation or atomic write errors without updating any session state.
    pub fn apply(home: &AppHome, change: ZoomChange) -> eyre::Result<Self> {
        Self::apply_if_current(home, change, None)
    }

    /// A pending wheel gesture must not overwrite a newer setting from another window.
    /// # Errors
    /// Returns a conflict if the preference changed before the delayed save.
    pub fn apply_if_current(
        home: &AppHome,
        change: ZoomChange,
        expected: Option<Self>,
    ) -> eyre::Result<Self> {
        const STALE: &str = "Content size changed elsewhere. Try the adjustment again";
        let path = home.file_path(Self::FILE);
        let _lock = FileLockGuard::acquire_exclusive(&path.with_extension("lock"))?;
        let current = Self::load(home)?;
        ensure!(expected.is_none_or(|size| size == current), "{STALE}");
        let prefs = current.changed(change);
        let json = facet_json::to_string_pretty(&prefs).map_err(|error| eyre!("{error}"))?;
        AtomicFileWriter::replace_checked(&path, json.as_bytes(), || {
            if Self::load(home).map_err(StoreError::invalid)? != current {
                return Err(StoreError::invalid(STALE));
            }
            Ok(())
        })?;
        Ok(prefs)
    }
}

#[test]
fn ruler_clamps_and_persists_independently_of_review_sessions() {
    let temp = tempfile::tempdir().unwrap();
    let home = AppHome(temp.path().to_path_buf());
    assert_eq!(
        ContentZoom::load(&home).unwrap().font_size,
        DEFAULT_FONT_SIZE
    );
    assert_eq!(
        ContentZoom::apply(&home, ZoomChange::Set(18))
            .unwrap()
            .font_size,
        18
    );
    assert_eq!(
        ContentZoom::apply(&home, ZoomChange::Step(1))
            .unwrap()
            .font_size,
        19
    );
    assert_eq!(ContentZoom::load(&home).unwrap().font_size, 19);
    assert_eq!(
        ContentZoom::apply(&home, ZoomChange::Step(i16::MAX))
            .unwrap()
            .font_size,
        MAX_FONT_SIZE
    );
    assert_eq!(
        ContentZoom::apply(&home, ZoomChange::Set(2))
            .unwrap()
            .font_size,
        MIN_FONT_SIZE
    );
    assert_eq!(
        ContentZoom::apply(&home, ZoomChange::Reset).unwrap(),
        ContentZoom::default()
    );
    let updated = ContentZoom::apply(&home, ZoomChange::Set(26)).unwrap();
    assert!(
        ContentZoom::apply_if_current(&home, ZoomChange::Step(-1), Some(ContentZoom::default()))
            .unwrap_err()
            .to_string()
            .contains("changed elsewhere")
    );
    assert_eq!(ContentZoom::load(&home).unwrap(), updated);
    fs::write(home.file_path(ContentZoom::FILE), b"{").unwrap();
    assert!(
        ContentZoom::apply(&home, ZoomChange::Reset)
            .unwrap_err()
            .to_string()
            .contains("Invalid reader.json")
    );
}
