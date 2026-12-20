use super::ComparedMethods;
use super::ReviewLabel;
use super::SessionLauncherState;
use super::VariantViewer;
use crate::domain::CompareFilter;
use crate::domain::ComparisonIdentity;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::ComparedPath;
use crate::operations::OperationError;
use crate::operations::SessionCompareOperation;
use crate::operations::SessionCompareReport;
use crate::store::SessionStore;
use crate::store::StoreError;
use crate::window_ipc::ReviewIdentity;
use std::collections::BTreeMap;

#[derive(Debug)]
pub(super) struct CompareResults {
    pub viewer: Option<Box<VariantViewer>>,
    pub methods: Option<Box<ComparedMethods>>,
    pub jar_reviews: bool,
    pub report: Box<SessionCompareReport>,
    pub targets: Vec<ReviewIdentity>,
    pub titles: BTreeMap<SessionId, ReviewLabel>,
    pub matching: Vec<usize>,
    pub position: usize,
    pub reveal: bool,
    /// Track a fully visible selection through a resize without forcing a
    /// manually scrolled list back to the selected row.
    pub visible_bottom: Option<f32>,
    pub focus: bool,
}

impl CompareResults {
    pub fn load(
        store: &SessionStore,
        sessions: &[SessionId],
        filter: CompareFilter,
        path: Option<&RepoRelativePath>,
        active: Option<&ReviewIdentity>,
        resume: bool,
    ) -> eyre::Result<Self> {
        let mut report = SessionCompareOperation::load(store, sessions)?;
        let mut targets = Vec::with_capacity(sessions.len());
        let mut titles = BTreeMap::new();
        let mut jar_reviews = true;
        for session in &report.sessions {
            let id = &session.session_id;
            let view = match active.filter(|a| a.session_id == *id) {
                Some(a) => a.view_id.clone(),
                None => SessionLauncherState::resolve_default_view(store, id)?,
            };
            let saved = store.load_view(id, &view)?;
            let source = store.load_session(id)?.source;
            jar_reviews &= source.jars.is_some();
            titles.insert(id.clone(), ReviewLabel::new(id, &source));
            targets.push(ReviewIdentity {
                session_id: id.clone(),
                view_id: saved.view_id,
                session_revision: session.session_revision,
                view_revision: saved.revision,
            });
        }
        ReviewLabel::distinguish(&mut titles);
        let matching = report.matching(&filter);
        let index = path.and_then(|p| matching.iter().position(|&i| report.paths[i].path == *p));
        eyre::ensure!(
            resume || path.is_none() || index.is_some(),
            "Choose a path that matches the current filters."
        );
        report.filter = filter;
        Ok(Self {
            viewer: None,
            methods: None,
            jar_reviews,
            report: Box::new(report),
            targets,
            titles,
            matching,
            position: index.unwrap_or_default(),
            reveal: true,
            visible_bottom: None,
            focus: true,
        })
    }

    pub fn ids(&self) -> Vec<SessionId> {
        self.targets.iter().map(|t| t.session_id.clone()).collect()
    }

    pub fn selected(&self) -> Option<&ComparedPath> {
        self.matching
            .get(self.position)
            .map(|&i| &self.report.paths[i])
    }

    /// Pick one representative from a group that has no explicit marks.
    /// Other versions on the same path may be outside the kind/name filter.
    pub fn next_unseen(&self) -> Option<&ReviewIdentity> {
        let path = self.selected()?;
        let filter = self.report.filter.paths();
        let matches = filter.predicate();
        let version = path.variants.iter().find(|v| {
            v.reviewed_in.is_empty()
                && matches(
                    &path.path,
                    v.old_path.as_ref(),
                    v.change_kind,
                    ReviewStatus::Pending,
                )
        })?;
        let id = version.sessions.first()?;
        self.targets.iter().find(|t| t.session_id == *id)
    }

    pub fn target(
        &self,
        session: &SessionId,
        path: &RepoRelativePath,
        revision: Revision,
    ) -> eyre::Result<(ReviewIdentity, ComparisonIdentity)> {
        eyre::ensure!(
            self.selected().is_some_and(
                |s| s.path == *path && s.variants.iter().any(|v| v.sessions.contains(session))
            ),
            "Select a path with a change in {session} before opening it."
        );
        let i = self
            .targets
            .iter()
            .position(|t| t.session_id == *session)
            .ok_or_else(|| eyre::eyre!("Missing target review {session}"))?;
        let target = &self.targets[i];
        if revision != target.view_revision {
            return Err(OperationError::Store(StoreError::RevisionConflict {
                entity: "view".into(),
                id: target.view_id.to_string(),
                expected: revision,
                actual: target.view_revision,
            })
            .into());
        }
        Ok((target.clone(), self.report.sessions[i].comparison.clone()))
    }
}
