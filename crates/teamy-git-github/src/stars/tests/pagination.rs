use super::LOGIN;
use super::NEW;
use super::RefreshStatus;
use super::TIE;
use super::page;
use super::query;
use super::response;
use super::row;
use super::run;
use super::saved;
use super::seed;
use tempfile::tempdir;

fn link(account: u64, page: u32, rel: &str) -> String {
    format!(
        "<ORIGIN/user/{account}/starred?sort=created&direction=desc&per_page=100&page={page}>; rel=\"{rel}\""
    )
}

fn first(name: &str) -> String {
    let next = link(123, 2, "next").replace("; rel", "; type=\"application/json\"; rel");
    let last = link(123, 2, "last");
    let body = row(10, name, NEW).replace("org/", "legacy_org/");
    response(
        200,
        &format!("Link: {next}, {last}\r\n"),
        &format!("[{body}]"),
    )
}

fn second(account: u64) -> String {
    let prev = link(account, 1, "prev");
    let start = link(account, 1, "first");
    let body = row(42, "tail", TIE);
    response(
        200,
        &format!("Link: {prev}, {start}\r\n"),
        &format!("[{body}]"),
    )
}

#[tokio::test]
async fn pins_numeric_links_but_requests_the_selected_login_and_accepts_a_rename() {
    let home = tempdir().unwrap();
    let (r, requests) = run(
        home.path(),
        query(Some(LOGIN), None),
        None,
        vec![first("old"), second(123), second(123), first("renamed")],
    )
    .await;
    assert_eq!(r.status, RefreshStatus::Complete, "{r:?}");
    assert_eq!((r.stored, r.pages, r.rechecked_pages), (2, 2, 2));
    assert!(
        requests
            .iter()
            .all(|s| s.starts_with("get /users/test-account/starred?"))
    );
    let snapshot = String::from_utf8(saved(home.path())).unwrap();
    assert!(snapshot.contains("legacy_org/renamed"));
    assert!(!snapshot.contains("legacy_org/old"));
}

#[tokio::test]
async fn one_hundred_equal_timestamps_do_not_end_the_scan_at_the_page_boundary() {
    let root = tempdir().unwrap();
    let rows = (1..=100)
        .map(|id| row(id, &format!("repo-{id}"), TIE))
        .collect::<Vec<_>>();
    let one = page(&rows, Some(2), "");
    let two = page(&[row(101, "still-tied", TIE)], None, "");
    let (r, _) = run(
        root.path(),
        query(Some(LOGIN), Some(TIE)),
        None,
        vec![one.clone(), two.clone(), two, one],
    )
    .await;
    assert_eq!(r.status, RefreshStatus::Partial, "{r:?}");
    assert_eq!((r.pages, r.rechecked_pages, r.observed), (2, 2, 101));
    assert_eq!(r.last_complete_at, None);
}

#[tokio::test]
async fn rejects_changed_numeric_accounts_duplicate_relations_and_changed_star_instants() {
    let home = tempdir().unwrap();
    seed(home.path()).await;
    let before = saved(home.path());
    for replies in [
        vec![first("old"), second(456)],
        vec![first("old").replace("/user/123/", "/user/123x/")],
        vec![first("old").replace("/user/123/", "/user/0/")],
        vec![first("old").replace("rel=\"next\"", "rel=\"next\"; rel=\"last\"")],
        vec![first("old").replace("rel=\"next\"", "anchor=\"/other\"; rel=\"next\"")],
        vec![first("old"), second(123), second(123).replace(TIE, NEW)],
        vec![first("old"), second(123), second(456)],
        vec![
            first("old"),
            second(123),
            second(123).replace("https://github.com", "https://elsewhere.invalid"),
        ],
    ] {
        let (r, _) = run(home.path(), query(None, None), None, replies).await;
        assert_eq!(r.status, RefreshStatus::Failed, "{r:?}");
        assert_eq!(saved(home.path()), before);
    }
}
