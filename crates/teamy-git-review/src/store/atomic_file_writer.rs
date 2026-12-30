use super::StoreError;
use std::fs;
use std::fs::File;
use std::fs::OpenOptions;
use std::io;
use std::io::ErrorKind;
use std::io::Write;
use std::path::Path;
use std::process;

#[derive(Debug)]
pub struct AtomicFileWriter;
impl AtomicFileWriter {
    fn prepare(target: &Path) -> Result<(), StoreError> {
        if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(|e| StoreError::io(parent, e))?;
        }
        Ok(())
    }

    fn write(mut file: File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()
    }

    /// # Errors
    /// Propagates staging, flush and replacement failures without truncating the target.
    pub fn replace_atomically(target: &Path, bytes: &[u8]) -> Result<(), StoreError> {
        Self::replace_checked(target, bytes, || Ok(()))
    }

    // Validate after the stage has been flushed. A non-cooperating editor may
    // have replaced the destination while the new data was being written.
    pub(crate) fn replace_checked(
        target: &Path,
        bytes: &[u8],
        check: impl FnMut() -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        Self::prepare(target)?;
        let mut name = target
            .file_name()
            .ok_or_else(|| StoreError::invalid("missing target filename"))?
            .to_owned();
        let suffix = getrandom::u64().map_err(|e| StoreError::io(target, e))?;
        name.push(format!(".{}.{suffix:016x}.tmp", process::id()));
        let stage = target.with_file_name(name);
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&stage)
            .map_err(|e| StoreError::io(&stage, e))?;
        let result = Self::write(file, bytes)
            .map_err(|e| StoreError::io(&stage, e))
            .and_then(|()| Self::replace(&stage, target, check));
        if result.is_err() {
            let _ = fs::remove_file(&stage);
        }
        result
    }

    #[cfg(not(windows))]
    fn replace(
        stage: &Path,
        target: &Path,
        mut check: impl FnMut() -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        check()?;
        fs::rename(stage, target).map_err(|error| StoreError::io(target, error))
    }

    #[cfg(windows)]
    fn replace(
        stage: &Path,
        target: &Path,
        mut check: impl FnMut() -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        use std::os::windows::ffi::OsStrExt;
        use std::thread;
        use std::time::Duration;
        use windows::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING;
        use windows::Win32::Storage::FileSystem::MOVEFILE_WRITE_THROUGH;
        use windows::Win32::Storage::FileSystem::MoveFileExW;
        use windows::core::PCWSTR;
        let wide = |path: &Path| {
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<u16>>()
        };
        let src = wide(stage);
        let dst = wide(target);
        let mut retries = 0;
        loop {
            // Another process can save during the backoff after a sharing violation.
            check()?;
            // SAFETY: Both buffers are NUL-terminated UTF-16 paths and outlive this synchronous call.
            let result = unsafe {
                MoveFileExW(
                    PCWSTR(src.as_ptr()),
                    PCWSTR(dst.as_ptr()),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            };
            if result.is_ok() {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            if retries == 8 || !matches!(error.raw_os_error(), Some(32 | 5)) {
                return Err(StoreError::io(target, error));
            }
            thread::sleep(Duration::from_millis(5 << retries));
            retries += 1;
        }
    }

    /// # Errors
    /// Refuses existing files and reports creation or sync failures.
    pub fn write_new_exclusive(target: &Path, bytes: &[u8]) -> Result<(), StoreError> {
        Self::prepare(target)?;
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(target)
            .map_err(|e| {
                if e.kind() == ErrorKind::AlreadyExists {
                    StoreError::AlreadyExists {
                        entity: "file".into(),
                        id: target.display().to_string(),
                    }
                } else {
                    StoreError::io(target, e)
                }
            })?;
        Self::write(file, bytes).map_err(|e| {
            let _ = fs::remove_file(target);
            StoreError::io(target, e)
        })
    }
}

#[cfg(windows)]
#[test]
fn guarded_windows_retry_checks_for_an_intervening_editor_save() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
    use windows::Win32::Storage::FileSystem::FILE_SHARE_WRITE;
    let home = tempfile::tempdir().unwrap();
    let target = home.path().join("keybindings.json");
    fs::write(&target, b"original").unwrap();
    // A sharing violation blocks the first rename. Simulate a write by
    // another editor just after the first comparison succeeded.
    let held = OpenOptions::new()
        .read(true)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .open(&target)
        .unwrap();
    let mut checks = 0;
    let error = AtomicFileWriter::replace_checked(&target, b"staged", || {
        checks += 1;
        if fs::read(&target).unwrap() != b"original" {
            return Err(StoreError::invalid("changed on disk"));
        }
        fs::write(&target, b"external").unwrap();
        Ok(())
    })
    .unwrap_err();
    drop(held);
    assert!(error.to_string().contains("changed on disk"), "{error}");
    assert_eq!(checks, 2);
    assert_eq!(fs::read(&target).unwrap(), b"external");
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 1);
}
