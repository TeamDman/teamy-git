use super::ReviewOpenRequest;
use super::snapshot_pack::SnapshotPack;
use crate::domain::GitObjectId;
use crate::domain::SessionId;
use crate::domain::ViewId;
use gix::ObjectId;
use gix::Repository;
use gix::ThreadSafeRepository;
use gix::actor::SignatureRef;
use gix::create;
use gix::open;
use std::fs;
use std::path::Path;
use tempfile::Builder;
use tempfile::TempDir;

impl SnapshotPack<'_> {
    /// Private, unpublished storage. The caller keeps the directory only
    /// after both the session and the initial view have been saved.
    pub(super) fn create(root: &Path) -> eyre::Result<(TempDir, Repository)> {
        fs::create_dir_all(root)?;
        let snapshot = Builder::new().prefix("comparison-").tempdir_in(root)?;
        let repo: Repository = ThreadSafeRepository::init_opts(
            snapshot.path(),
            create::Kind::Bare,
            create::Options::default(),
            open::Options::isolated(),
        )?
        .into();
        Ok((snapshot, repo.with_object_memory()))
    }

    /// Deterministic identities describe source bytes independently of the
    /// user's Git identity or clock. Keep legacy folder commit messages.
    pub(super) fn finish(
        mut self,
        label: &str,
        trees: (ObjectId, ObjectId),
        session_id: Option<SessionId>,
        view_id: Option<ViewId>,
    ) -> eyre::Result<ReviewOpenRequest> {
        let actor = SignatureRef {
            name: "Teamy Git".into(),
            email: "snapshot@localhost".into(),
            time: "0 +0000",
        };
        let repo = self.repo;
        let base = repo.commit_as(
            actor,
            actor,
            "HEAD",
            format!("{label} base"),
            trees.0,
            [] as [ObjectId; 0],
        )?;
        let head = repo.commit_as(
            actor,
            actor,
            "HEAD",
            format!("{label} head"),
            trees.1,
            [base],
        )?;
        let request = ReviewOpenRequest {
            repo_path: repo.git_dir().to_owned(),
            base: GitObjectId::parse(base.to_string())?,
            head: GitObjectId::parse(head.to_string())?,
            merge_base: None,
            remote_url: None,
            pr_number: None,
            session_id,
            view_id,
        };
        self.flush()?;
        Ok(request)
    }
}
