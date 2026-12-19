use super::StoreError;
use std::fs;
use std::fs::File;
use std::fs::OpenOptions;
use std::path::Path;

#[derive(Debug)]
pub struct FileLockGuard {
    _file: File,
}

impl FileLockGuard {
    fn open(path: &Path) -> Result<File, StoreError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| StoreError::io(parent, e))?;
        }
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|e| StoreError::io(path, e))
    }

    /// Closing the handle releases the lock. Keep the lock file for other processes.
    /// # Errors
    /// Returns the underlying directory, open or lock failure.
    pub fn acquire_exclusive(lock_path: &Path) -> Result<Self, StoreError> {
        let file = Self::open(lock_path)?;
        file.lock().map_err(|e| StoreError::io(lock_path, e))?;
        Ok(Self { _file: file })
    }

    /// Closing the handle releases the lock. Keep the lock file for other processes.
    /// # Errors
    /// Returns the underlying directory, open or lock failure.
    pub fn acquire_shared(lock_path: &Path) -> Result<Self, StoreError> {
        let file = Self::open(lock_path)?;
        file.lock_shared()
            .map_err(|e| StoreError::io(lock_path, e))?;
        Ok(Self { _file: file })
    }
}
