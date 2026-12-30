use super::LOGIN;
use super::NEW;
use super::OLD;
use super::RefreshReceipt;
use super::RefreshStatus;
use super::StarStore;
use super::TIE;
use super::page;
use super::query;
use super::response;
use super::row;
use super::run;
use super::saved;
use super::seed;
use super::server;
use std::fs;
use std::fs::OpenOptions;
use teamy_cancellation::CancellationToken;
use tempfile::tempdir;

#[tokio::test]
async fn aborts_a_shifting_page_limit_or_out_of_order_scan_without_publication() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let p1 = page(&[row(11, "n", NEW)], Some(2), "");
    let p2 = page(&[row(10, "o", OLD)], None, "");
    for (limit, replies, reason) in [
        (Some(1), vec![p1.clone()], "page limit"),
        (
            None,
            vec![
                p1.clone(),
                p2.clone(),
                p2.clone(),
                page(&[row(12, "shifted", NEW)], Some(2), ""),
            ],
            "changed during pagination",
        ),
        (
            None,
            vec![
                p1.clone(),
                p2.clone(),
                page(&[row(16, "tail", TIE)], None, ""),
            ],
            "changed during pagination",
        ),
        (None, vec![p1.clone(), page(&[], Some(3), "")], "Empty page"),
        (
            None,
            vec![page(&[row(15, "a", OLD), row(16, "b", NEW)], None, "")],
            "descending",
        ),
        (None, vec![p1.clone(), response(500, "", "")], "500"),
        (None, vec![p1.clone(), response(200, "", "[{")], "Malformed"),
        (None, vec![p1.clone(), response(304, "", "")], "304"),
    ] {
        let (r, _) = run(root, query(None, None), limit, replies).await;
        assert_eq!(r.status, RefreshStatus::Failed, "{r:?}");
        assert!(r.error.as_deref().unwrap().contains(reason), "{r:?}");
        assert_eq!(saved(root), before);
    }
}

#[tokio::test]
async fn rejects_foreign_or_ambiguous_links_redirects_large_or_invalid_data() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let good = "ORIGIN/users/test-account/starred?per_page=100&direction=desc&sort=created&page=2";
    for url in [
        good.replace("ORIGIN", "https://example.invalid"),
        good.replace("test-account", "someone-else"),
        good.replace("page=2", "page=1"),
        good.replace("page=2", "page=4"),
        good.replace("desc", "asc"),
        format!("{good}&since=1"),
        format!("{good}&page=2"),
        format!("{good}#fragment"),
        "broken".to_owned(),
    ] {
        let bad = response(200, &format!("Link: <{url}>; rel=\"next\"\r\n"), "[]");
        let (r, _) = run(root, query(None, None), None, vec![bad]).await;
        assert_eq!(r.status, RefreshStatus::Failed, "{url}");
        assert_eq!(r.requests, 1);
        assert_eq!(saved(root), before);
    }
    for bad in [
        response(302, "Location: https://example.invalid/\r\n", ""),
        response(200, "", r#"[{"id":1}]"#),
        page(&[row(0, "zero", NEW)], None, ""),
        page(
            &[row(2, "wrong", NEW).replace("\"id\":2", "\"id\":2,\"private\":true")],
            None,
            "",
        ),
        page(&[row(2, "test", "not a date")], None, ""),
        page(
            &[row(2, "bad", NEW).replace("https://github.com", "https://elsewhere.invalid")],
            None,
            "",
        ),
        page(&vec![row(20, "over", NEW); 101], None, ""),
        "HTTP/1.1 200 OK\r\nContent-Length: 5000000\r\nConnection: close\r\n\r\n".to_owned(),
    ] {
        let (r, _) = run(root, query(None, None), None, vec![bad]).await;
        assert_eq!(r.status, RefreshStatus::Failed, "{r:?}");
        assert_eq!(r.requests, 1);
        assert_eq!(saved(root), before);
    }
}

#[tokio::test]
async fn records_rate_limits_without_changing_the_default_user_or_frontier() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    for code in [403, 429] {
        let denied = response(
            code,
            "Retry-After: 37\r\nX-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: 1840000000\r\n",
            "private response body",
        );
        let (r, _) = run(root, query(Some("other"), Some(OLD)), None, vec![denied]).await;
        assert_eq!(r.status, RefreshStatus::RateLimited);
        assert_eq!(
            (
                r.http_status,
                r.retry_after_seconds,
                r.rate_remaining,
                r.rate_reset_unix
            ),
            (Some(code), Some(37), Some(0), Some(1_840_000_000))
        );
        assert_eq!(saved(root), before);
        let bytes = fs::read(root.join("hub/stars/last-failure-other.json")).unwrap();
        let receipt: RefreshReceipt = facet_json::from_slice(&bytes).unwrap();
        assert_eq!(receipt, r);
        assert!(
            !String::from_utf8(bytes)
                .unwrap()
                .contains("private response body")
        );
        assert_eq!(
            StarStore::new(root)
                .list(&query(None, None))
                .unwrap()
                .refresh
                .user
                .as_str(),
            LOGIN
        );
    }
}

#[tokio::test]
async fn a_successful_last_request_can_commit_but_zero_quota_stops_another_page() {
    let home = tempdir().unwrap();
    let root = home.path();
    let last = |next| {
        page(&[row(4, "repo", NEW)], next, "").replace(
            "Connection: close",
            "X-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: 1840000000\r\nConnection: close",
        )
    };
    let (r, _) = run(root, query(Some(LOGIN), None), None, vec![last(None)]).await;
    assert_eq!(r.status, RefreshStatus::Complete);
    let before = saved(root);
    let (r, _) = run(root, query(None, None), None, vec![last(Some(2))]).await;
    assert_eq!(r.status, RefreshStatus::RateLimited);
    assert_eq!((r.requests, r.pages, r.http_status), (1, 1, Some(200)));
    assert_eq!(r.rate_reset_unix, Some(1_840_000_000));
    assert_eq!(saved(root), before);
}

#[tokio::test]
async fn cancellation_while_waiting_for_page_two_is_receipted_and_releases_writer() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let token = CancellationToken::new();
    let (store, handle) = server(
        root,
        vec![page(&[row(22, "new", NEW)], Some(2), ""), "CANCEL".into()],
        Some(token.clone()),
    );
    let _outcome = token
        .cancellable_scope(
            |scope| async move { store.refresh(&query(None, None), None, &scope).await },
        )
        .await;
    assert_eq!(handle.join().unwrap().len(), 2);
    assert!(token.is_cancelled());
    assert_eq!(saved(root), before);
    let bytes = fs::read(root.join("hub/stars/last-failure-test-account.json")).unwrap();
    let r: RefreshReceipt = facet_json::from_slice(&bytes).unwrap();
    assert_eq!(r.status, RefreshStatus::Cancelled);
    assert_eq!((r.pages, r.stored, r.removed), (1, 2, 0));
    let (retry, _) = run(
        root,
        query(None, None),
        None,
        vec![page(&[row(1, "retained", NEW)], None, "")],
    )
    .await;
    assert_eq!(retry.status, RefreshStatus::Complete);
}

#[tokio::test]
async fn a_failure_receipt_is_returned_even_if_its_file_cannot_be_written() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    fs::create_dir(root.join("hub/stars/last-failure-test-account.json")).unwrap();
    let (r, _) = run(root, query(None, None), None, vec![response(429, "", "")]).await;
    assert_eq!(r.status, RefreshStatus::RateLimited);
    assert_eq!(r.http_status, Some(429));
    let reason = r.error.unwrap();
    assert!(reason.contains("rate limit") && reason.contains("Could not save"));
    assert_eq!(saved(root), before);
}

#[tokio::test]
async fn readers_see_last_commit_and_another_writer_cannot_start() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .open(root.join("hub/stars/refresh.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    let store = StarStore::new(root);
    assert_eq!(store.list(&query(None, None)).unwrap().records.len(), 2);
    let (r, _) = run(root, query(None, None), None, vec![]).await;
    assert_eq!(r.status, RefreshStatus::Busy);
    assert_eq!(r.requests, 0);
    assert_eq!(saved(root), before);
}

#[cfg(windows)]
#[tokio::test]
async fn a_blocked_atomic_rename_preserves_the_catalog_and_its_frontier() {
    use std::os::windows::fs::OpenOptionsExt;

    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    // An editor that permits reading and writing but denies FILE_SHARE_DELETE.
    let handle = OpenOptions::new()
        .read(true)
        .share_mode(0x1 | 0x2)
        .open(root.join("hub/stars/catalog.json"))
        .unwrap();
    let (r, _) = run(
        root,
        query(None, None),
        None,
        vec![page(&[row(1, "retained", NEW)], None, "")],
    )
    .await;
    assert_eq!(r.status, RefreshStatus::Failed);
    assert_eq!((r.stored, r.removed, r.observed), (2, 0, 1));
    assert_eq!(r.newest_starred_at.unwrap().to_string(), TIE);
    assert_eq!(saved(root), before);
    let bytes = fs::read(root.join("hub/stars/last-failure-test-account.json")).unwrap();
    assert_eq!(facet_json::from_slice::<RefreshReceipt>(&bytes).unwrap(), r);
    drop(handle);
    let (retry, _) = run(
        root,
        query(None, None),
        None,
        vec![page(&[row(1, "retained", NEW)], None, "")],
    )
    .await;
    assert_eq!((retry.status, retry.removed), (RefreshStatus::Complete, 1));
}

#[tokio::test]
async fn refuses_inconsistent_saved_coverage_or_identity_without_network_or_repair() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let original = String::from_utf8(saved(root)).unwrap();
    for (valid, invalid) in [
        (r#""pages":1"#, r#""pages":0"#),
        (r#""requests":1"#, r#""requests":2"#),
        (r#""observed":2"#, r#""observed":1"#),
        (r#""duplicates":0"#, r#""duplicates":101"#),
        (r#""status":"complete""#, r#""status":"partial""#),
        (r#""id":2"#, r#""id":1"#),
        ("org/before", "org/../before"),
        ("api.github.com", "api.example.invalid"),
    ] {
        let broken = original.replace(valid, invalid);
        assert_ne!(broken, original);
        fs::write(root.join("hub/stars/catalog.json"), &broken).unwrap();
        let (store, thread) = server(root, vec![], None);
        let error = store.list(&query(None, None)).unwrap_err();
        let result = CancellationToken::new()
            .with_async_scope(|scope| async move {
                store.refresh(&query(None, None), None, &scope).await
            })
            .await
            .unwrap_err();
        assert_eq!(result.to_string(), error.to_string());
        assert_eq!(thread.join().unwrap().len(), 0);
        assert_eq!(saved(root), broken.as_bytes());
    }
}

#[tokio::test]
async fn unknown_schema_is_never_overwritten() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let invalid = String::from_utf8(saved(root))
        .unwrap()
        .replace("\"schema_version\":2", "\"schema_version\":999");
    fs::write(root.join("hub/stars/catalog.json"), invalid.as_bytes()).unwrap();
    let (store, handle) = server(root, vec![], None);
    let error = store.list(&query(None, None)).unwrap_err();
    assert!(error.to_string().contains("schema"));
    let error = CancellationToken::new()
        .with_async_scope(
            |scope| async move { store.refresh(&query(None, None), None, &scope).await },
        )
        .await
        .unwrap_err();
    assert!(error.to_string().contains("schema"));
    assert_eq!(handle.join().unwrap().len(), 0);
    assert_eq!(saved(root), invalid.as_bytes());
}

#[tokio::test]
async fn new_full_receipts_require_visible_rows_and_fresh_verification() {
    let home = tempdir().unwrap();
    seed(home.path()).await;
    let store = StarStore::new(home.path());
    let mut receipt = store.list(&query(None, None)).unwrap().refresh;
    assert!(receipt.consistent_coverage());
    receipt.pages = 2;
    receipt.requests = 4;
    receipt.rechecked_pages = 2;
    receipt.required_requests = Some(4);
    receipt.http_status = Some(304);
    assert!(!receipt.consistent_coverage());
    receipt.http_status = Some(200);
    assert!(receipt.consistent_coverage());
    receipt.stored = 0;
    receipt.observed = 0;
    receipt.newest_starred_at = None;
    assert!(!receipt.consistent_coverage());
    receipt.required_requests = None;
    assert!(
        receipt.consistent_coverage(),
        "Preserve v1 catalog readability"
    );
}
