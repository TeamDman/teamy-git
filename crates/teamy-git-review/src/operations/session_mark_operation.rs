use super::ChangedFileReport;
use super::FilesListOperation;
use super::OperationError;
use super::SessionMarkReport;
use super::SessionMarkRequest;
use super::SessionShowReport;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::StateProvenance;
use crate::store::SessionStore;
use crate::store::StoredSession;
use std::collections::BTreeSet;

#[derive(Debug)]
pub struct SessionMarkOperation;

impl SessionMarkOperation {
    /// Mark a group of changed paths in a single revision-checked write.
    ///
    /// # Errors
    /// Rejects unknown paths, empty requests and stale session revisions.
    pub fn execute(
        store: &SessionStore,
        request: SessionMarkRequest,
    ) -> Result<SessionMarkReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        OperationError::check_revision(&session, request.expected_revision)?;
        let (_, files) = FilesListOperation::changes(&session)?;
        Self::save(store, session, request, files.iter().map(|f| &f.path))
    }

    /// # Errors
    /// Rejects a stale review or a path outside the supplied change list.
    pub fn mark_listed(
        store: &SessionStore,
        request: SessionMarkRequest,
        loaded: &SessionShowReport,
        files: &[ChangedFileReport],
    ) -> Result<SessionMarkReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        OperationError::check_revision(&session, request.expected_revision)?;
        if session.session_id != loaded.session_id
            || session.source != loaded.source
            || session.comparison != loaded.comparison
        {
            return Err(OperationError::invalid(
                "Reload the changed comparison before updating progress.",
            ));
        }
        Self::save(store, session, request, files.iter().map(|f| &f.path))
    }

    fn save<'a>(
        store: &SessionStore,
        session: StoredSession,
        request: SessionMarkRequest,
        files: impl Iterator<Item = &'a RepoRelativePath>,
    ) -> Result<SessionMarkReport, OperationError> {
        if request.paths.is_empty() {
            return Err(OperationError::invalid(
                "Specify at least one changed path.",
            ));
        }
        let changed: BTreeSet<_> = files.collect();
        let mut reviewed = session
            .reviewed_files
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>();
        for path in request.paths {
            if !changed.contains(&path) {
                return Err(OperationError::missing("changed file", path));
            }
            match request.status {
                ReviewStatus::Pending => {
                    reviewed.remove(&path);
                }
                ReviewStatus::Reviewed => {
                    reviewed.insert(path);
                }
            }
        }
        // Every path in the batch is moving in the same direction. A repeated
        // request with no effect must not invalidate an open draft editor.
        let changed_count = reviewed.len().abs_diff(session.reviewed_files.len());
        let saved = if changed_count == 0 {
            session
        } else {
            store
                .mutate_session(&request.session_id, request.expected_revision, |saved| {
                    saved.reviewed_files = reviewed.into_iter().collect();
                    Ok(())
                })?
                .0
        };
        Ok(SessionMarkReport {
            session_id: saved.session_id,
            session_revision: saved.revision,
            changed_count,
            reviewed_count: saved.reviewed_files.len(),
            file_count: changed.len(),
            provenance: StateProvenance::Saved,
        })
    }
}
