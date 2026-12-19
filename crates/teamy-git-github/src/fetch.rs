use crate::PullDetails;
use crate::PullRequestLink;
use eyre::WrapErr;
use gix::ObjectId;
use gix::Repository;
use gix::ThreadSafeRepository;
use gix::bstr::BString;
use gix::create;
use gix::open;
use gix::progress::Discard;
use gix::remote::Direction;
use gix::remote::fetch::Shallow;
use gix::remote::fetch::Tags;
use gix::remote::ref_map::Options;
use std::fs;
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::Builder;
use tempfile::TempDir;

impl PullDetails {
    /// Make a bare snapshot in the caller's app home. Drop it automatically
    /// if fetching, validating or saving the session fails.
    ///
    /// # Errors
    /// Rejects bad pins and incomplete fetches. Never opens a work tree.
    pub fn fetch(&self, root: &Path, interrupt: &AtomicBool) -> eyre::Result<TempDir> {
        let link = PullRequestLink::parse(&self.url)?;
        eyre::ensure!(
            link.number == self.pull.number,
            "Mismatched pull request number."
        );
        let ids = self.ids()?;
        fs::create_dir_all(root)?;
        let snapshot = Builder::new().prefix("pull-").tempdir_in(root)?;
        let repo: Repository = ThreadSafeRepository::init_opts(
            snapshot.path(),
            create::Kind::Bare,
            create::Options::default(),
            open::Options::isolated().filter_config_section(|_| false),
        )?
        .into();
        let url = format!("{}.git", link.repository.url());
        let specs = ids
            .iter()
            .map(|id| BString::from(format!("{id}:refs/heads/pin-{id}")));
        // Neither Git's URL rewriting nor local credentials are involved.
        let remote = repo
            .remote_at_without_url_rewrite(url.as_str())?
            .with_fetch_tags(Tags::None)
            .with_refspecs(specs, Direction::Fetch)?;
        let connection = remote
            .connect(Direction::Fetch)?
            .with_credentials(|_| Ok(None));
        connection
            .prepare_fetch(Discard, Options::default())?
            .with_shallow(Shallow::DepthAtRemote(NonZeroU32::MIN))
            .receive(Discard, interrupt)
            .wrap_err("GitHub could not deliver the pinned commits")?;
        for id in ids {
            repo.find_commit(id)
                .wrap_err_with(|| format!("GitHub did not deliver commit {id}"))?
                .tree()?;
        }
        Ok(snapshot)
    }

    fn ids(&self) -> eyre::Result<Vec<ObjectId>> {
        let mut ids = Vec::with_capacity(3);
        for sha in [&self.pull.head.sha, &self.pull.base.sha, &self.merge_base] {
            eyre::ensure!(sha.len() == 40, "Expected a full SHA-1 pin.");
            let id = ObjectId::from_hex(sha.as_bytes())?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        Ok(ids)
    }
}

#[test]
fn only_distinct_validated_pins_are_fetched() {
    use crate::PullRef;
    use crate::PullSummary;
    let base = "a".repeat(40);
    let mut details = PullDetails {
        url: "https://github.com/owner/project/pull/1".into(),
        pull: PullSummary {
            number: 1,
            title: "PR".to_owned(),
            state: "open".to_owned(),
            draft: false,
            base: PullRef {
                sha: base.clone(),
                label: "main".into(),
            },
            head: PullRef {
                sha: "b".repeat(40),
                label: "topic".into(),
            },
        },
        merge_base: base,
    };
    assert_eq!(details.ids().unwrap().len(), 2);
    details.merge_base = "c".repeat(40);
    assert_eq!(details.ids().unwrap().len(), 3);
    details.merge_base = "refs/heads/main".into();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("pulls");
    let error = details.fetch(&root, &AtomicBool::new(false)).unwrap_err();
    assert!(error.to_string().contains("SHA-1"));
    assert!(!root.exists());
}
