use super::ChangeVariant;
use super::ComparedPath;
use super::ComparedSession;
use super::DifferenceCounts;
use super::FilesListOperation;
use super::OperationError;
use super::SessionCompareReport;
use super::parallel_files::MAX_WORKERS;
use super::parallel_files::read_in_order;
use crate::domain::ChangeOverlap;
use crate::domain::ChangedFile;
use crate::domain::CompareFilter;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::store::SessionStore;
use crate::store::StoredSession;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

#[derive(Debug)]
pub struct SessionCompareOperation;

impl SessionCompareOperation {
    /// Compare the paths in pinned gix tree diffs without decoding source
    /// for line counts. Only explicit marks contribute to review coverage.
    /// # Errors
    /// Fails for unknown or duplicate sessions, invalid limits or unreadable comparisons.
    pub fn page(
        store: &SessionStore,
        ids: &[SessionId],
        filter: CompareFilter,
        offset: usize,
        limit: usize,
    ) -> Result<SessionCompareReport, OperationError> {
        if !(1..=1000).contains(&limit) {
            return Err(OperationError::invalid("Choose a limit from 1 to 1000."));
        }
        let mut report = Self::load(store, ids)?;
        let indices = report.matching(&filter);
        report.matching_paths = indices.len();
        report.filter = filter;
        report.offset = offset;
        report.paths = indices
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|i| report.paths[i].clone())
            .collect();
        Ok(report)
    }

    fn group(
        paths: &mut BTreeMap<RepoRelativePath, Vec<ChangeVariant>>,
        session: StoredSession,
        files: Vec<ChangedFile>,
    ) -> ComparedSession {
        let file_count = files.len();
        let id = &session.session_id;
        for file in files {
            let reviewed = session.reviewed_files.binary_search(&file.path).is_ok();
            let variants = paths.entry(file.path.clone()).or_default();
            let index = variants
                .iter()
                .position(|v| v.matches(&file))
                .unwrap_or_else(|| {
                    variants.push(ChangeVariant::new(file));
                    variants.len() - 1
                });
            let variant = &mut variants[index];
            variant.sessions.push(id.clone());
            if reviewed {
                variant.reviewed_in.push(id.clone());
            }
        }
        ComparedSession {
            session_id: session.session_id,
            session_revision: session.revision,
            comparison: session.comparison,
            file_count,
        }
    }

    /// Load complete results for interactive filtering.
    /// # Errors
    /// Rejects missing or repeated sessions and unreadable comparisons.
    pub fn load(
        store: &SessionStore,
        ids: &[SessionId],
    ) -> Result<SessionCompareReport, OperationError> {
        if ids.len() < 2 || ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err(OperationError::invalid(
                "Choose at least two different sessions. Supply each --session once.",
            ));
        }
        let mut sessions = Vec::with_capacity(ids.len());
        let mut paths: BTreeMap<RepoRelativePath, Vec<ChangeVariant>> = BTreeMap::new();
        for batch in ids.chunks(MAX_WORKERS) {
            let reviews = read_in_order(store, batch.to_vec(), 1, |store, id| {
                let session = store.load_session(&id)?;
                let (_, files) = FilesListOperation::changes(&session)?;
                Ok((session, files))
            })?;
            for (session, files) in reviews {
                sessions.push(Self::group(&mut paths, session, files));
            }
        }
        let mut report = SessionCompareReport {
            file_count: sessions.iter().map(|session| session.file_count).sum(),
            sessions,
            distinct_changes: 0,
            reviewed_changes: 0,
            total_paths: paths.len(),
            common_paths: 0,
            subset_paths: 0,
            unique_paths: 0,
            different_paths: 0,
            differences: DifferenceCounts::default(),
            filter: CompareFilter::default(),
            matching_paths: paths.len(),
            offset: 0,
            paths: Vec::with_capacity(paths.len()),
            provenance: StateProvenance::Saved,
        };
        for (path, variants) in paths {
            report.distinct_changes += variants.len();
            report.reviewed_changes += variants
                .iter()
                .filter(|v| !v.reviewed_in.is_empty())
                .count();
            let difference = ComparedPath::classify(&variants);
            let overlap = if let Some(reason) = difference {
                report.differences.record(reason);
                report.different_paths += 1;
                ChangeOverlap::Different
            } else if variants[0].sessions.len() == 1 {
                report.unique_paths += 1;
                ChangeOverlap::Unique
            } else if variants[0].sessions.len() == ids.len() {
                report.common_paths += 1;
                ChangeOverlap::Common
            } else {
                report.subset_paths += 1;
                ChangeOverlap::Subset
            };
            report.paths.push(ComparedPath {
                path,
                overlap,
                difference,
                variants,
            });
        }
        Ok(report)
    }
}
