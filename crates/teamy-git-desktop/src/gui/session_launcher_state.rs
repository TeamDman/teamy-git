use crate::domain::LauncherMode;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ReviewFoldersOperation;
use crate::operations::ReviewFoldersRequest;
use crate::operations::ReviewGithubOperation;
use crate::operations::ReviewGithubRequest;
use crate::operations::ReviewOpenOperation;
use crate::operations::ReviewOpenReport;
use crate::operations::ReviewOpenRequest;
use crate::operations::ReviewPairsOperation;
use crate::operations::ReviewPairsReport;
use crate::operations::SessionListEntry;
use crate::operations::SessionListOperation;
use crate::store::SessionStore;
use crate::store::StoredWorkspace;
use chrono::DateTime;
use std::cmp::Reverse;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use teamy_cancellation::CancellationToken;
use teamy_git_github::PullRequestLink;

#[derive(Clone, Debug, Default)]
pub struct SessionLauncherState {
    pub sessions: Vec<SessionListEntry>,
    pub load_error: Option<String>,
    pub workspace: StoredWorkspace,
    pub workspace_error: Option<String>,
    pub repo_path: String,
    pub mode: LauncherMode,
    pub github_url: String,
    pub advanced: bool,
    pub base_folder: String,
    pub folder_base_commit: Option<String>,
    pub folder_base_prefix: String,
    pub head_folder: String,
    pub folder_pairs: Vec<String>,
    pub base: String,
    pub head: String,
    pub merge_base: String,
    pub pr_number: String,
    pub session_id: String,
    pub form_error: Option<String>,
}
impl SessionLauncherState {
    pub(super) fn configure_base(
        &mut self,
        revision: Option<String>,
        prefix: Option<String>,
        clear: bool,
    ) -> eyre::Result<()> {
        if !clear && revision.is_none() && prefix.is_none() {
            return Ok(());
        }
        eyre::ensure!(
            self.mode == LauncherMode::Folders,
            "--base-commit, --base-prefix and --clear-base-commit require folder mode."
        );
        if clear {
            eyre::ensure!(
                revision.is_none() && prefix.is_none(),
                "Choose a Git base or clear it."
            );
            self.folder_base_commit = None;
            self.folder_base_prefix.clear();
            return Ok(());
        }
        if let Some(value) = revision {
            eyre::ensure!(!value.trim().is_empty(), "Choose a tag, branch or commit.");
            self.folder_base_commit = Some(value);
            self.folder_pairs.clear();
        }
        if let Some(value) = prefix {
            eyre::ensure!(
                self.folder_base_commit.is_some(),
                "--base-prefix requires --base-commit."
            );
            self.folder_base_prefix = value;
        }
        Ok(())
    }

    pub(super) fn git_folder_base(&self) -> Option<&str> {
        self.folder_base_commit
            .as_deref()
            .filter(|_| self.mode == LauncherMode::Folders)
    }

    pub(super) fn git_folder_prefix(&self) -> Option<&str> {
        let prefix = self.folder_base_prefix.trim();
        (self.git_folder_base().is_some() && !prefix.is_empty()).then_some(prefix)
    }

    pub(super) fn pairs(&self) -> eyre::Result<ReviewPairsReport> {
        eyre::ensure!(
            self.git_folder_base().is_none(),
            "Matching subfolders requires two folders. Clear the Git base first with --clear-base-commit."
        );
        ReviewPairsOperation::execute(
            Path::new(self.base_folder.trim()),
            Path::new(self.head_folder.trim()),
        )
    }

    pub(super) fn is_batch(&self) -> bool {
        self.mode == LauncherMode::Folders && self.folder_pairs.len() > 1
    }

    pub(super) fn single_pair(&self) -> Option<&str> {
        match self.folder_pairs.as_slice() {
            [key] if self.mode == LauncherMode::Folders => Some(key.as_str()),
            _ => None,
        }
    }

    pub(super) fn select_folders(
        &mut self,
        pair: Option<String>,
        batch: &[String],
        all_sources: bool,
        clear: bool,
    ) -> eyre::Result<()> {
        let many = all_sources || !batch.is_empty();
        if !clear && pair.is_none() && !many {
            return Ok(());
        }
        eyre::ensure!(
            self.mode == LauncherMode::Folders,
            "--pair, --all-sources and --clear-pair require folder mode"
        );
        eyre::ensure!(
            !(clear && (many || pair.is_some()) || many && pair.is_some()),
            "Choose --pair, --all-sources or --clear-pair."
        );
        if let Some(key) = pair {
            self.pairs()?.resolve(&key)?;
            self.folder_pairs = vec![key.replace('\\', "/")];
        } else if many {
            self.folder_pairs = self.pairs()?.batch_keys(batch, all_sources)?;
        } else {
            self.folder_pairs.clear();
        }
        Ok(())
    }

    pub(super) fn ready(&self) -> bool {
        match self.mode {
            LauncherMode::Commits => {
                !self.repo_path.trim().is_empty()
                    && !self.base.trim().is_empty()
                    && !self.head.trim().is_empty()
            }
            LauncherMode::Folders => {
                !self.base_folder.trim().is_empty()
                    && !self.head_folder.trim().is_empty()
                    && self.git_folder_base().is_none_or(|r| !r.trim().is_empty())
            }
            LauncherMode::Github => PullRequestLink::parse(&self.github_url).is_ok(),
        }
    }

    #[must_use]
    pub fn load(store: &SessionStore) -> Self {
        let mut state = Self {
            base: "HEAD^".into(),
            head: "HEAD".into(),
            ..Self::default()
        };
        state.refresh(store);
        state
    }

    pub fn refresh(&mut self, store: &SessionStore) {
        match store.workspace() {
            Ok(workspace) => {
                self.workspace = workspace;
                self.workspace_error = None;
            }
            Err(error) => {
                self.workspace = StoredWorkspace::default();
                self.workspace_error = Some(error.to_string());
            }
        }
        match SessionListOperation::execute(store) {
            Ok(mut report) => {
                report.sessions.sort_by_cached_key(|entry| {
                    (
                        Reverse(DateTime::parse_from_rfc3339(&entry.updated_at).ok()),
                        Reverse(entry.updated_at.clone()),
                        entry.session_id.clone(),
                    )
                });
                self.sessions = report.sessions;
                self.load_error = None;
            }
            Err(error) => {
                self.sessions.clear();
                self.load_error = Some(error.to_string());
            }
        }
    }

    /// # Errors
    /// Returns a store error or reports that the session has no saved views.
    pub fn resolve_default_view(
        store: &SessionStore,
        session_id: &SessionId,
    ) -> eyre::Result<ViewId> {
        let views = store.list_view_ids(session_id)?;
        let default = ViewId::default_view();
        if views.contains(&default) {
            return Ok(default);
        }
        views
            .into_iter()
            .next()
            .ok_or_else(|| eyre::eyre!("Session {session_id} has no saved views"))
    }

    fn request(&self) -> eyre::Result<ReviewOpenRequest> {
        let repo = self.repo_path.trim();
        eyre::ensure!(!repo.is_empty(), "Enter a repository path.");
        let merge = self.merge_base.trim();
        let pr = self.pr_number.trim();
        let session = self.session_id.trim();
        Ok(ReviewOpenRequest {
            pr_number: if pr.is_empty() {
                None
            } else {
                Some(
                    pr.parse::<u64>()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or_else(|| eyre::eyre!("Enter a PR number of at least 1."))?,
                )
            },
            session_id: (!session.is_empty())
                .then(|| SessionId::parse(session))
                .transpose()?,
            ..ReviewOpenRequest::from_revisions(
                Path::new(repo),
                &self.base,
                &self.head,
                (!merge.is_empty()).then_some(merge),
            )?
        })
    }

    pub(super) fn open(&self, store: &SessionStore) -> eyre::Result<ReviewOpenReport> {
        eyre::ensure!(
            !self.is_batch(),
            "A batch opens comparison results instead of a single review."
        );
        match self.mode {
            LauncherMode::Commits => Ok(ReviewOpenOperation::execute(store, self.request()?)?),
            LauncherMode::Github => {
                let session = self.session_id.trim();
                ReviewGithubOperation::execute(
                    store,
                    ReviewGithubRequest {
                        link: PullRequestLink::parse(&self.github_url)?,
                        session_id: (!session.is_empty())
                            .then(|| SessionId::parse(session))
                            .transpose()?,
                        view_id: None,
                    },
                    &AtomicBool::new(false),
                )
            }
            LauncherMode::Folders => {
                let session = self.session_id.trim();
                CancellationToken::new().with_scope(|cancel| {
                    ReviewFoldersOperation::execute_with_base(
                        store,
                        ReviewFoldersRequest {
                            base: self.base_folder.trim().into(),
                            head: self.head_folder.trim().into(),
                            session_id: (!session.is_empty())
                                .then(|| SessionId::parse(session))
                                .transpose()?,
                            view_id: None,
                        }
                        .select_pair(self.single_pair())?,
                        self.git_folder_base(),
                        self.git_folder_prefix(),
                        &cancel,
                    )
                })
            }
        }
    }

    /// # Errors
    /// Records and returns validation, Git and storage errors.
    pub fn submit_open_review(
        &mut self,
        store: &SessionStore,
    ) -> Result<(SessionId, ViewId), String> {
        let result = self.open(store);
        match result {
            Ok(report) => {
                self.form_error = None;
                self.session_id.clear();
                self.refresh(store);
                Ok((report.session_id, report.view_id))
            }
            Err(error) => {
                let message = error.to_string();
                self.form_error = Some(message.clone());
                Err(message)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ComparisonIdentity;
    use crate::domain::DiffSettings;
    use crate::domain::ExplorerLayout;
    use crate::domain::GitObjectId;
    use crate::domain::RenderMode;
    use crate::domain::ReviewSource;
    use crate::domain::Revision;
    use crate::paths::AppHome;
    use crate::store::CURRENT_SCHEMA_VERSION;
    use crate::store::StoredSession;
    use crate::store::StoredView;
    use crate::store::ViewSplitRatios;
    use std::fs;
    use tempfile::TempDir;

    fn save(store: &SessionStore, id: &str, updated_at: &str) -> StoredView {
        let session_id = SessionId::parse(id).unwrap();
        let base = GitObjectId::parse("a".repeat(40)).unwrap();
        let session = StoredSession {
            schema_version: CURRENT_SCHEMA_VERSION,
            session_id: session_id.clone(),
            revision: Revision::INITIAL,
            created_at: updated_at.into(),
            updated_at: updated_at.into(),
            source: ReviewSource {
                repo_path: "repo".into(),
                folders: None,
                remote_url: None,
                pr_number: None,
            },
            comparison: ComparisonIdentity {
                base: base.clone(),
                merge_base: base,
                head: GitObjectId::parse("b".repeat(40)).unwrap(),
            },
            drafts: vec![],
            reviewed_files: Vec::new(),
        };
        let view = StoredView {
            schema_version: CURRENT_SCHEMA_VERSION,
            session_id,
            view_id: ViewId::parse("alpha").unwrap(),
            revision: Revision::INITIAL,
            updated_at: updated_at.into(),
            explorer_visible: true,
            drafts_visible: false,
            explorer_layout: ExplorerLayout::default(),
            diff: DiffSettings::default(),
            expanded_dirs: vec![],
            selected_file: None,
            open_tabs: vec![],
            render_mode: RenderMode::PlainSource,
            scroll_anchor: None,
            split_ratios: ViewSplitRatios::default(),
        };
        store.create_session(&session, &view).unwrap();
        view
    }

    #[test]
    fn newest_first_by_instant_then_timestamp_then_id() {
        let temp = TempDir::new().unwrap();
        let store = SessionStore::new(AppHome(temp.path().into()));
        save(&store, "old", "2026-01-01T00:00:00.1Z");
        save(&store, "z", "2026-01-01T00:00:00.101Z");
        save(&store, "a", "2026-01-01T00:00:00.101Z");
        save(&store, "offset", "2026-01-01T01:00:00.101+01:00");
        let launcher = SessionLauncherState::load(&store);
        assert_eq!(
            launcher
                .sessions
                .iter()
                .map(|entry| entry.session_id.as_str())
                .collect::<Vec<_>>(),
            ["offset", "a", "z", "old"]
        );
    }

    #[test]
    fn refresh_clears_stale_entries_and_recovers_after_a_read_error() {
        let temp = TempDir::new().unwrap();
        let store = SessionStore::new(AppHome(temp.path().into()));
        let view = save(&store, "session", "2026-01-01T00:00:00Z");
        let path = store.session_file_path(&view.session_id);
        let saved = fs::read(&path).unwrap();
        let mut launcher = SessionLauncherState::load(&store);
        assert_eq!(launcher.sessions.len(), 1);
        fs::write(&path, b"{").unwrap();
        launcher.refresh(&store);
        assert!(launcher.load_error.is_some());
        assert_eq!(launcher.sessions, []);
        fs::write(&path, saved).unwrap();
        launcher.refresh(&store);
        assert_eq!(launcher.load_error, None);
        assert_eq!(launcher.sessions.len(), 1);
    }

    #[test]
    fn prefer_default_over_first_view() {
        let temp = TempDir::new().unwrap();
        let store = SessionStore::new(AppHome(temp.path().into()));
        let mut view = save(&store, "session", "2026-01-01T00:00:00Z");
        let resolve =
            || SessionLauncherState::resolve_default_view(&store, &view.session_id).unwrap();
        assert_eq!(resolve(), view.view_id);
        view.view_id = ViewId::default_view();
        store.create_view(&view).unwrap();
        assert_eq!(resolve(), view.view_id);
    }

    #[test]
    fn invalid_form_fields_are_reported_before_opening_the_repo() {
        let temp = TempDir::new().unwrap();
        let store = SessionStore::new(AppHome(temp.path().into()));
        let mut form = SessionLauncherState::default();
        let check = |form: &mut SessionLauncherState| {
            let expected = form.request().unwrap_err().to_string();
            assert_eq!(form.submit_open_review(&store).unwrap_err(), expected);
            assert_eq!(form.form_error.as_ref(), Some(&expected));
        };
        form.repo_path = " ".into();
        check(&mut form);
        form.repo_path = "repo".into();
        for value in [" ", "bad"] {
            form.base = value.into();
            check(&mut form);
        }
        form.base = "a".repeat(40);
        for value in [" ", "bad"] {
            form.head = value.into();
            check(&mut form);
        }
        form.head = "b".repeat(40);
        form.merge_base = "bad".into();
        check(&mut form);
        form.merge_base.clear();
        for value in ["0", "-1", "bad"] {
            form.pr_number = value.into();
            check(&mut form);
        }
        form.pr_number = " 1 ".into();
        form.session_id = "bad/id".into();
        check(&mut form);
        form.session_id = " ok ".into();
        assert_eq!(form.request().unwrap().session_id.unwrap().as_str(), "ok");
    }
}
