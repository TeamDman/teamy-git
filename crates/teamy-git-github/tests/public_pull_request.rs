use gix::ObjectId;
use gix::open::Options;
use std::sync::atomic::AtomicBool;
use teamy_git_github::GithubApi;
use teamy_git_github::PullRequestLink;

#[test]
#[ignore = "contacts the public GitHub API and downloads an isolated shallow snapshot"]
fn public_pull_request() -> eyre::Result<()> {
    let link = PullRequestLink::parse("https://github.com/TeamDman/teamy-docs/pull/4")?;
    let api = GithubApi::public()?;
    let details = api.inspect(&link)?;
    assert_eq!(details.pull.number, 4);
    assert_eq!(details.url, link.url());
    let home = tempfile::tempdir()?;
    let snapshot = details.fetch(home.path(), &AtomicBool::new(false))?;
    assert!(snapshot.path().starts_with(home.path()));
    let repo = gix::open_opts(snapshot.path(), Options::isolated())?;
    assert!(repo.is_bare());
    assert!(repo.is_shallow()?);
    for sha in [
        &details.pull.base.sha,
        &details.pull.head.sha,
        &details.merge_base,
    ] {
        let id = ObjectId::from_hex(sha.as_bytes())?;
        assert_eq!(repo.find_commit(id)?.id, id);
    }
    Ok(())
}
