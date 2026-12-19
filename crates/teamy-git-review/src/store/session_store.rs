use super::AtomicFileWriter;
use super::FileLockGuard;
use super::SchemaHeader;
use super::StoreError;
use super::StoredSession;
use super::StoredView;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::paths::AppHome;
use chrono::Utc;
use facet::Facet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct SessionStore {
    app_home: AppHome,
}

impl SessionStore {
    #[must_use]
    pub fn new(app_home: AppHome) -> Self {
        Self { app_home }
    }

    #[must_use]
    pub fn app_home(&self) -> &AppHome {
        &self.app_home
    }

    fn sessions(&self) -> PathBuf {
        self.app_home.0.join("sessions")
    }

    #[must_use]
    pub fn session_file_path(&self, session_id: &SessionId) -> PathBuf {
        self.sessions()
            .join(session_id.as_str())
            .join("session.json")
    }

    #[must_use]
    pub fn view_file_path(&self, session_id: &SessionId, view_id: &ViewId) -> PathBuf {
        self.sessions()
            .join(session_id.as_str())
            .join("views")
            .join(format!("{view_id}.json"))
    }

    pub(super) fn read<T: Facet<'static>>(
        path: &Path,
        entity: &str,
        id: &str,
    ) -> Result<T, StoreError> {
        let bytes = fs::read(path).map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                StoreError::NotFound {
                    entity: entity.into(),
                    id: id.into(),
                }
            } else {
                StoreError::io(path, e)
            }
        })?;
        let json = String::from_utf8(bytes).map_err(|e| StoreError::corrupt(path, e))?;
        SchemaHeader::preflight(path, &json)?;
        facet_json::from_str(&json).map_err(|e| StoreError::corrupt(path, e))
    }

    pub(super) fn save<T: Facet<'static>>(path: &Path, record: &T) -> Result<(), StoreError> {
        let json = facet_json::to_string_pretty(record).map_err(StoreError::invalid)?;
        AtomicFileWriter::replace_atomically(path, json.as_bytes())
    }

    fn require_absent(path: &Path, entity: &str, id: &str) -> Result<(), StoreError> {
        if path.try_exists().map_err(|e| StoreError::io(path, e))? {
            return Err(StoreError::AlreadyExists {
                entity: entity.into(),
                id: id.into(),
            });
        }
        Ok(())
    }

    fn require_present(path: &Path, entity: &str, id: &str) -> Result<(), StoreError> {
        if !path.try_exists().map_err(|e| StoreError::io(path, e))? {
            return Err(StoreError::NotFound {
                entity: entity.into(),
                id: id.into(),
            });
        }
        Ok(())
    }

    /// # Errors
    /// Rejects invalid or existing records and propagates lock and write errors.
    pub fn create_session(
        &self,
        session: &StoredSession,
        initial_view: &StoredView,
    ) -> Result<(), StoreError> {
        session.validate()?;
        initial_view.validate()?;
        if session.session_id != initial_view.session_id {
            return Err(StoreError::invalid(
                "initial view belongs to another session",
            ));
        }
        let path = self.session_file_path(&session.session_id);
        let _session_lock = FileLockGuard::acquire_exclusive(&path.with_extension("lock"))?;
        Self::require_absent(&path, "session", session.session_id.as_str())?;
        let view = self.view_file_path(&session.session_id, &initial_view.view_id);
        let _view_lock = FileLockGuard::acquire_exclusive(&view.with_extension("lock"))?;
        Self::require_absent(&view, "view", initial_view.view_id.as_str())?;
        // Publish the session last so readers can always find its initial layout.
        Self::save(&view, initial_view)?;
        if let Err(error) = Self::save(&path, session) {
            let _ = fs::remove_file(view);
            return Err(error);
        }
        Ok(())
    }

    /// # Errors
    /// Requires a valid session and a new view ID. Propagates lock and write errors.
    pub fn create_view(&self, view: &StoredView) -> Result<(), StoreError> {
        view.validate()?;
        self.load_session(&view.session_id)?;
        let path = self.view_file_path(&view.session_id, &view.view_id);
        let _lock = FileLockGuard::acquire_exclusive(&path.with_extension("lock"))?;
        Self::require_absent(&path, "view", view.view_id.as_str())?;
        Self::save(&path, view)
    }

    fn entries(
        dir: &Path,
    ) -> Result<impl Iterator<Item = Result<fs::DirEntry, StoreError>> + '_, StoreError> {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => Some(entries),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(StoreError::io(dir, e)),
        };
        Ok(entries
            .into_iter()
            .flatten()
            .map(|entry| entry.map_err(|e| StoreError::io(dir, e))))
    }

    /// # Errors
    /// Propagates enumeration and metadata errors.
    pub fn list_session_ids(&self) -> Result<Vec<SessionId>, StoreError> {
        let mut ids = Vec::new();
        for entry in Self::entries(&self.sessions())? {
            let entry = entry?;
            if entry
                .file_type()
                .map_err(|e| StoreError::io(&entry.path(), e))?
                .is_dir()
                && let Some(name) = entry.file_name().to_str()
                && let Ok(id) = SessionId::parse(name)
                && entry
                    .path()
                    .join("session.json")
                    .try_exists()
                    .map_err(|e| StoreError::io(&entry.path(), e))?
            {
                ids.push(id);
            }
        }
        ids.sort();
        Ok(ids)
    }

    /// # Errors
    /// Propagates session and directory read errors.
    pub fn list_view_ids(&self, session_id: &SessionId) -> Result<Vec<ViewId>, StoreError> {
        self.load_session(session_id)?;
        let mut ids = Vec::new();
        for entry in Self::entries(&self.sessions().join(session_id.as_str()).join("views"))? {
            let entry = entry?;
            if entry
                .file_type()
                .map_err(|e| StoreError::io(&entry.path(), e))?
                .is_file()
                && let Some(name) = entry
                    .file_name()
                    .to_str()
                    .and_then(|s| s.strip_suffix(".json"))
                && let Ok(id) = ViewId::parse(name)
            {
                ids.push(id);
            }
        }
        ids.sort();
        Ok(ids)
    }

    fn read_session(path: &Path, session_id: &SessionId) -> Result<StoredSession, StoreError> {
        let record: StoredSession = Self::read(path, "session", session_id.as_str())?;
        if record.session_id != *session_id {
            return Err(StoreError::corrupt(
                path,
                "session identity does not match path",
            ));
        }
        record
            .validate()
            .map_err(|e| StoreError::corrupt(path, e))?;
        Ok(record)
    }

    /// # Errors
    /// Reports missing, unsupported or corrupt session data and I/O failures.
    #[tracing::instrument(name = "load_session", level = "info", skip_all)]
    pub fn load_session(&self, session_id: &SessionId) -> Result<StoredSession, StoreError> {
        SessionId::parse(session_id.as_str()).map_err(StoreError::invalid)?;

        let path = self.session_file_path(session_id);
        Self::require_present(&path, "session", session_id.as_str())?;
        let _lock = FileLockGuard::acquire_shared(&path.with_extension("lock"))?;
        Self::read_session(&path, session_id)
    }

    /// # Errors
    /// Rejects stale revisions, invalid changes and failed reads or writes.
    pub fn mutate_session<T, F>(
        &self,
        session_id: &SessionId,
        expected_revision: Revision,
        f: F,
    ) -> Result<(StoredSession, T), StoreError>
    where
        F: FnOnce(&mut StoredSession) -> Result<T, StoreError>,
    {
        SessionId::parse(session_id.as_str()).map_err(StoreError::invalid)?;

        let path = self.session_file_path(session_id);
        Self::require_present(&path, "session", session_id.as_str())?;
        let _lock = FileLockGuard::acquire_exclusive(&path.with_extension("lock"))?;
        let mut record = Self::read_session(&path, session_id)?;
        if record.revision != expected_revision {
            return Err(StoreError::RevisionConflict {
                entity: "session".into(),
                id: session_id.to_string(),
                expected: expected_revision,
                actual: record.revision,
            });
        }
        let result = f(&mut record)?;
        if record.session_id != *session_id {
            return Err(StoreError::invalid("cannot change session identity"));
        }
        record.revision = expected_revision.next().map_err(StoreError::invalid)?;
        record.updated_at = Utc::now().to_rfc3339();
        record.validate()?;
        Self::save(&path, &record)?;
        Ok((record, result))
    }

    fn read_view(
        path: &Path,
        session_id: &SessionId,
        view_id: &ViewId,
    ) -> Result<StoredView, StoreError> {
        let record: StoredView = Self::read(path, "view", view_id.as_str())?;
        if record.session_id != *session_id || record.view_id != *view_id {
            return Err(StoreError::corrupt(
                path,
                "view identity does not match path",
            ));
        }
        record
            .validate()
            .map_err(|e| StoreError::corrupt(path, e))?;
        Ok(record)
    }

    /// # Errors
    /// Reports missing, unsupported or corrupt view data and I/O failures.
    pub fn load_view(
        &self,
        session_id: &SessionId,
        view_id: &ViewId,
    ) -> Result<StoredView, StoreError> {
        SessionId::parse(session_id.as_str()).map_err(StoreError::invalid)?;
        ViewId::parse(view_id.as_str()).map_err(StoreError::invalid)?;
        let path = self.view_file_path(session_id, view_id);
        Self::require_present(&path, "view", view_id.as_str())?;
        let _lock = FileLockGuard::acquire_shared(&path.with_extension("lock"))?;
        Self::read_view(&path, session_id, view_id)
    }

    /// # Errors
    /// Rejects stale revisions, invalid changes and failed reads or writes.
    pub fn mutate_view<T, F>(
        &self,
        session_id: &SessionId,
        view_id: &ViewId,
        expected_revision: Revision,
        f: F,
    ) -> Result<(StoredView, T), StoreError>
    where
        F: FnOnce(&mut StoredView) -> Result<T, StoreError>,
    {
        SessionId::parse(session_id.as_str()).map_err(StoreError::invalid)?;
        ViewId::parse(view_id.as_str()).map_err(StoreError::invalid)?;
        let path = self.view_file_path(session_id, view_id);
        Self::require_present(&path, "view", view_id.as_str())?;
        let _lock = FileLockGuard::acquire_exclusive(&path.with_extension("lock"))?;
        let mut record = Self::read_view(&path, session_id, view_id)?;
        if record.revision != expected_revision {
            return Err(StoreError::RevisionConflict {
                entity: "view".into(),
                id: view_id.to_string(),
                expected: expected_revision,
                actual: record.revision,
            });
        }
        let result = f(&mut record)?;
        if record.session_id != *session_id || record.view_id != *view_id {
            return Err(StoreError::invalid("cannot change view identity"));
        }
        record.revision = expected_revision.next().map_err(StoreError::invalid)?;
        record.updated_at = Utc::now().to_rfc3339();
        record.validate()?;
        Self::save(&path, &record)?;
        Ok((record, result))
    }
}
