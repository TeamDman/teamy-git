mod account;
mod failures;
mod fixture;
mod interactive;
mod pagination;
mod scale;

use super::RefreshReceipt;
use super::RefreshStatus;
use super::StarQuery;
use super::StarStore;
use super::StarTime;
use super::StarUser;
use fixture::LOGIN;
use fixture::NEW;
use fixture::OLD;
use fixture::TIE;
use fixture::page;
use fixture::response;
use fixture::row;
use fixture::saved;
use fixture::server;
use std::path::Path;
use teamy_cancellation::CancellationToken;
use tempfile::tempdir;

fn query(user: Option<&str>, since: Option<&str>) -> StarQuery {
    StarQuery::new(user, since).unwrap()
}

async fn run(
    home: &Path,
    input: StarQuery,
    limit: Option<u32>,
    replies: Vec<String>,
) -> (RefreshReceipt, Vec<String>) {
    let (store, thread) = server(home, replies, None);
    let result = CancellationToken::new()
        .with_async_scope(|scope| async move { store.refresh(&input, limit, &scope).await })
        .await
        .unwrap();
    (result, thread.join().unwrap())
}

async fn seed(home: &Path) {
    let (receipt, requests) = run(
        home,
        query(Some("Test-Account"), None),
        None,
        vec![page(
            &[row(1, "before", TIE), row(2, "keep", OLD)],
            None,
            "",
        )],
    )
    .await;
    assert_eq!(receipt.status, RefreshStatus::Complete, "{receipt:?}");
    assert_eq!(receipt.stored, 2);
    assert_eq!(requests.len(), 1);
    assert!(requests[0].starts_with(
        "get /users/test-account/starred?sort=created&direction=desc&per_page=100&page=1 http/1.1"
    ));
}

#[test]
fn parses_one_inclusive_instant_and_preserves_precision() {
    let now = StarTime::try_from("2026-12-02T00:00:00.123456789Z".to_owned()).unwrap();
    let relative = StarTime::cutoff("24h", now).unwrap();
    assert_eq!(
        relative,
        StarTime::cutoff("2026-12-01T01:00:00.123456789+01:00", now).unwrap()
    );
    assert_eq!(relative.to_string(), "2026-12-01T00:00:00.123456789Z");
    assert_eq!(StarTime::cutoff("0s", now).unwrap(), now);
    assert_eq!(
        StarTime::cutoff("1d 2h", now).unwrap().to_string(),
        "2026-11-30T22:00:00.123456789Z"
    );
    for bad in [
        "",
        "yesterday",
        "-1h",
        "2026-12-01",
        "2026-12-01T00:00:00",
        "50000years",
    ] {
        assert!(StarTime::cutoff(bad, now).is_err(), "{bad}");
    }
    assert_eq!(StarUser::parse("Git_User").unwrap().as_str(), "git_user");
    for bad in ["", "a/b", "a?token", "x@y", "a.b", "---", "_", "x y"] {
        let error = StarUser::parse(bad).unwrap_err();
        assert!(error.to_string().contains("username"));
    }
}

#[tokio::test]
async fn partial_keeps_ties_renames_and_old_rows_until_a_full_reconciliation() {
    let home = tempdir().unwrap();
    let root = home.path();
    let store = StarStore::new(root);
    let error = store.list(&query(None, None)).unwrap_err();
    assert!(error.to_string().contains("--user"));
    assert!(!root.join("hub").exists());
    seed(root).await;
    let before = store.list(&query(None, None)).unwrap();
    let cached = response(304, "", "");
    let (r, requests) = run(
        root,
        query(None, Some("2026-12-01T02:00:00+02:00")),
        None,
        vec![
            page(
                &[row(1, "renamed", NEW), row(4, "tie-a", TIE)],
                Some(2),
                "one",
            ),
            page(
                &[
                    row(4, "tie-a", TIE),
                    row(5, "tie-b", TIE),
                    row(6, "outside", OLD),
                ],
                Some(3),
                "two",
            ),
            cached.clone(),
            cached,
        ],
    )
    .await;
    assert_eq!(r.status, RefreshStatus::Partial, "{r:?}");
    assert_eq!(
        (r.pages, r.rechecked_pages, r.requests, r.duplicates),
        (2, 2, 4, 1)
    );
    assert_eq!((r.observed, r.stored, r.removed), (3, 4, 0));
    assert_eq!(r.last_complete_at, before.refresh.last_complete_at);
    assert!(!requests[0].contains("if-none-match"));
    assert!(requests[1].contains("page=2 "));
    assert!(requests[2].contains("if-none-match: \"two\""));
    assert!(requests[3].contains("if-none-match: \"one\""));
    let list = store.list(&query(Some("TEST-ACCOUNT"), None)).unwrap();
    assert_eq!(
        list.records.iter().map(|v| v.id).collect::<Vec<_>>(),
        [1, 4, 5, 2]
    );
    assert_eq!(list.records[0].full_name, "org/renamed");
    assert_eq!(list.records[0].topics, ["cli", "catalog"]);
    assert_eq!(list.records[3], before.records[1]);
    assert_eq!(list.records[0].starred_at.to_string(), NEW);
    assert_ne!(list.records[0].observed_at, list.records[0].starred_at);
    let bytes = saved(root);
    let filtered = store.list(&query(None, Some(TIE))).unwrap();
    assert_eq!(filtered.records.len(), 3);
    assert_eq!(saved(root), bytes);
    let (r, _) = run(
        root,
        query(None, None),
        None,
        vec![page(&[row(5, "tie-b", TIE)], None, "")],
    )
    .await;
    assert_eq!(
        (r.status, r.removed, r.stored),
        (RefreshStatus::Complete, 3, 1)
    );
    let (r, _) = run(root, query(None, None), None, vec![page(&[], None, "")]).await;
    assert_eq!(
        (r.status, r.removed, r.stored),
        (RefreshStatus::VisibilityUnknown, 0, 1)
    );
    assert_eq!(store.list(&query(None, None)).unwrap().records.len(), 1);
}

#[tokio::test]
async fn full_scan_rechecks_every_page_and_defaults_are_account_scoped() {
    let home = tempdir().unwrap();
    let root = home.path();
    let p1 = page(&[row(12, "first", NEW)], Some(2), "");
    let p2 = page(&[row(13, "second", TIE)], None, "");
    let (r, requests) = run(
        root,
        query(Some(LOGIN), None),
        None,
        vec![p1.clone(), p2.clone(), p2, p1],
    )
    .await;
    assert_eq!(r.status, RefreshStatus::Complete, "{r:?}");
    assert_eq!(r.stored, 2);
    assert!(requests.iter().all(|v| !v.contains("if-none-match")));
    let (r, _) = run(
        root,
        query(Some("Bob"), Some(TIE)),
        None,
        vec![page(&[row(12, "other", OLD)], None, "")],
    )
    .await;
    assert_eq!(r.status, RefreshStatus::Partial);
    assert_eq!(r.last_complete_at, None);
    let store = StarStore::new(root);
    assert_eq!(
        store
            .list(&query(None, None))
            .unwrap()
            .refresh
            .user
            .as_str(),
        "bob"
    );
    assert_eq!(
        store.list(&query(Some(LOGIN), None)).unwrap().records.len(),
        2
    );
    assert_eq!(
        store
            .list(&query(None, None))
            .unwrap()
            .refresh
            .user
            .as_str(),
        "bob"
    );
}
