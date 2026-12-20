use super::ComparedMethod;
use super::ComparedMethodChange;
use super::MethodTarget;
use super::OperationError as Error;
use super::SessionMethodsReport;
use crate::domain::BlobId;
use crate::domain::MethodCoverage;
use crate::domain::MethodEvidence;
use crate::domain::MethodKey;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use teamy_git_jar::MAX_ENTRY_BYTES;
use teamy_git_jar::class_evidence;
use teamy_git_jar::readable_descriptors;

#[derive(Debug)]
pub struct SessionMethodsOperation;

#[derive(Default)]
struct Groups {
    changes: BTreeMap<MethodKey, Vec<ComparedMethodChange>>,
    members: usize,
    names: usize,
}

impl Groups {
    fn record(&mut self, id: &SessionId, method: MethodEvidence) -> Result<(), Error> {
        let (key, occurrence) = ComparedMethodChange::split(id.clone(), method);
        self.members += 1;
        let changes = self.changes.entry(key).or_insert_with_key(|k| {
            self.names += k.name.len() + k.descriptor.len();
            Vec::new()
        });
        if self.members > 65_536 || self.names > 32 * 1024 * 1024 {
            return Err(Error::invalid(
                "Too many changed methods. Compare fewer JAR reviews at a time.",
            ));
        }
        changes.push(occurrence);
        Ok(())
    }

    fn finish(self, total: usize) -> Vec<ComparedMethod> {
        let labels = readable_descriptors(self.changes.keys().map(|key| key.descriptor.as_str()));
        let mut methods: Vec<_> = self
            .changes
            .into_iter()
            .zip(labels)
            .map(|((method, changes), signature)| ComparedMethod {
                signature,
                method,
                coverage: if changes.len() == total {
                    MethodCoverage::Every
                } else {
                    MethodCoverage::Subset
                },
                changes,
            })
            .collect();
        // Stable sort keeps exact JVM name and descriptor order within each frequency.
        methods.sort_by_key(|m| Reverse(m.changes.len()));
        methods
    }
}

impl SessionMethodsOperation {
    /// Compare the changes within each saved JAR pair by exact JVM name and descriptor.
    /// No archive is reopened. Only the requested class payloads are read.
    /// # Errors
    /// Rejects mixed reviews, missing paths, repeated sessions or excessive results.
    #[tracing::instrument(name = "compare_methods", level = "info", skip_all)]
    pub fn load(
        store: &SessionStore,
        ids: &[SessionId],
        path: &RepoRelativePath,
    ) -> Result<SessionMethodsReport, Error> {
        if ids.len() < 2 || ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err(Error::invalid(
                "Choose at least two different JAR reviews. Supply each --session once.",
            ));
        }
        if path.as_str().strip_suffix(".class").is_none() {
            return Err(Error::invalid("Choose a .class entry in JAR reviews."));
        }
        let mut groups = Groups::default();
        let mut targets = Vec::with_capacity(ids.len());
        for id in ids {
            targets.push(Self::read(store, id, path, &mut groups)?);
        }
        let changed_classes = targets.iter().filter(|t| t.jar.is_some()).count();
        if changed_classes == 0 {
            return Err(Error::missing("changed class", path));
        }
        let method_changes = groups.members;
        let methods = groups.finish(ids.len());
        Ok(SessionMethodsReport {
            path: path.clone(),
            targets,
            changed_classes,
            method_changes,
            total_methods: methods.len(),
            every_count: methods
                .iter()
                .filter(|m| m.coverage == MethodCoverage::Every)
                .count(),
            matching_methods: methods.len(),
            offset: 0,
            methods,
            provenance: StateProvenance::Saved,
        })
    }

    fn read(
        store: &SessionStore,
        id: &SessionId,
        path: &RepoRelativePath,
        groups: &mut Groups,
    ) -> Result<MethodTarget, Error> {
        let session = store.load_session(id)?;
        let pair = session
            .source
            .jars
            .as_ref()
            .ok_or_else(|| Error::invalid(format!("Review {id} is not a JAR comparison.")))?;
        let reader = GitReviewReader::open_source(&session.source)?;
        let pin = |commit| -> Result<Option<BlobId>, Error> {
            let Some((blob, size)) = reader.pinned_blob(commit, path)? else {
                return Ok(None);
            };
            if size > MAX_ENTRY_BYTES as u64 {
                return Err(Error::invalid("Pinned class exceeds the JAR entry limit."));
            }
            Ok(Some(blob))
        };
        let base_blob_id = pin(&session.comparison.merge_base)?;
        let head_blob_id = pin(&session.comparison.head)?;
        let jar = if base_blob_id == head_blob_id {
            None
        } else {
            let a = base_blob_id
                .as_ref()
                .map(|b| reader.read_blob_bytes(b))
                .transpose()?;
            let b = head_blob_id
                .as_ref()
                .map(|b| reader.read_blob_bytes(b))
                .transpose()?;
            let evidence = class_evidence(a.as_deref(), b.as_deref());
            for method in evidence.methods {
                groups.record(id, method)?;
            }
            Some(evidence.summary)
        };
        Ok(MethodTarget {
            session_id: id.clone(),
            session_revision: session.revision,
            target: pair.target.clone(),
            comparison: session.comparison,
            base_blob_id,
            head_blob_id,
            jar,
            reviewed: session.reviewed_files.binary_search(path).is_ok(),
        })
    }

    /// # Errors
    /// Fails if the comparison cannot be loaded or the page size is invalid.
    pub fn page(
        store: &SessionStore,
        ids: &[SessionId],
        path: &RepoRelativePath,
        query: &str,
        coverage: Option<MethodCoverage>,
        offset: usize,
        limit: usize,
    ) -> Result<SessionMethodsReport, Error> {
        if !(1..=1000).contains(&limit) {
            return Err(Error::invalid("Choose a limit from 1 to 1000."));
        }
        let mut report = Self::load(store, ids, path)?;
        let mut matches = report.matching(query, coverage).into_iter().peekable();
        report.matching_methods = matches.len();
        report.offset = offset;
        report.methods = report
            .methods
            .into_iter()
            .enumerate()
            .filter_map(|(i, m)| matches.next_if_eq(&i).map(|_| m))
            .skip(offset)
            .take(limit)
            .collect();
        Ok(report)
    }
}
