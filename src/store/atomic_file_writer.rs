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
            .and_then(|()| Self::replace(&stage, target).map_err(|e| StoreError::io(target, e)));
        if result.is_err() {
            let _ = fs::remove_file(&stage);
        }
        result
    }

    #[cfg(not(windows))]
    fn replace(stage: &Path, target: &Path) -> io::Result<()> {
        fs::rename(stage, target)
    }

    #[cfg(windows)]
    fn replace(stage: &Path, target: &Path) -> io::Result<()> {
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
                return Err(error);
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
