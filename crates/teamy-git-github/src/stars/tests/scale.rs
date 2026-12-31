//! A synthetic public account with GitHub-sized pages. No live requests.
use super::LOGIN;
use super::RefreshReceipt;
use super::RefreshStatus;
use super::StarQuery;
use super::StarStore;
use super::page;
use super::query;
use super::response;
use super::row;
use super::run;
use super::saved;
use super::seed;
use super::server;
use chrono::DateTime;
use chrono::Utc;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use teamy_cancellation::CancellationToken;
use tempfile::tempdir;

const SIZE: u32 = 4_747;
const PAGES: u32 = 48;

pub(super) fn batch(count: u32, page_number: u32, limit: u32, used: u32) -> String {
    let mut links = Vec::new();
    let mut link = |number: u32, relation: &str| {
        links.push(format!(
            "<ORIGIN/user/123/starred?sort=created&direction=desc&per_page=100&page={number}>; rel=\"{relation}\""
        ));
    };
    if page_number > 1 {
        link(1, "first");
        link(page_number - 1, "prev");
    }
    let last = count.div_ceil(100);
    if page_number < last {
        link(page_number + 1, "next");
        link(last, "last");
    }
    let mut headers = format!(
        "X-RateLimit-Limit: {limit}\r\nX-RateLimit-Remaining: {}\r\nX-RateLimit-Reset: {}\r\nETag: \"p{page_number}\"\r\n",
        limit - used,
        Utc::now().timestamp() + 3600
    );
    if !links.is_empty() {
        write!(headers, "Link: {}\r\n", links.join(", ")).unwrap();
    }
    // Include a representative amount of nested metadata outside our
    // projection. A full-size wire page is about 0.7 MiB, not a list of IDs.
    let additional = format!(
        r#""private":false,"owner":{{"login":"org","id":7,"type":"Organization"}},"permissions":{{"pull":true}},"extra":"{}","created_at":"#,
        "x".repeat(7_000)
    );
    let first = count - (page_number - 1) * 100;
    let rows = (first.saturating_sub(99).max(1)..=first)
        .rev()
        .map(|id| {
            let at = DateTime::from_timestamp(1_700_000_000 + i64::from(id) * 3600, 0).unwrap();
            row(u64::from(id), &format!("repo-{id}"), &at.to_rfc3339())
                .replace("\"created_at\":", &additional)
        })
        .collect::<Vec<_>>();
    response(200, &headers, &format!("[{}]", rows.join(",")))
}

fn replies(count: u32, budget: u32, forward: u32, reverse: u32) -> Vec<String> {
    (1..=forward)
        .chain((1..=reverse).map(|n| PAGES + 1 - n))
        .zip(1..=budget)
        .map(|(number, used)| batch(count, number, budget, used))
        .collect()
}

async fn resume(
    root: &Path,
    input: StarQuery,
    limit: Option<u32>,
    responses: Vec<String>,
) -> (RefreshReceipt, Vec<String>) {
    let (store, thread) = server(root, responses, None);
    let receipt = CancellationToken::new()
        .with_async_scope(|scope| async move { store.resume(&input, limit, &scope).await })
        .await
        .unwrap();
    (receipt, thread.join().unwrap())
}

async fn seed_account(root: &Path) {
    let (r, _) = run(
        root,
        query(Some(LOGIN), None),
        None,
        replies(SIZE + 1, 100, PAGES, PAGES),
    )
    .await;
    assert_eq!(
        (r.status, r.stored),
        (RefreshStatus::Complete, 4_748),
        "{r:?}"
    );
}

#[tokio::test]
async fn quota_stages_48_pages_then_48_fresh_rechecks_reconcile_4747_stars() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed_account(root).await;
    let store = StarStore::new(root);
    let old = store.list(&query(None, None)).unwrap();
    let before = saved(root);
    let (r, calls) = run(root, query(None, None), None, replies(SIZE, 60, PAGES, 0)).await;
    assert_eq!(r.status, RefreshStatus::RateLimited);
    assert_eq!(
        (calls.len(), r.requests, r.pages, r.rechecked_pages),
        (48, 48, 48, 0)
    );
    assert_eq!((r.rate_remaining, r.rate_limit), (Some(12), Some(60)));
    assert_eq!(r.required_requests, Some(96));
    assert_eq!(r.resume_until, Some(r.started_at.resume_deadline()));
    let reason = r.error.as_deref().unwrap();
    for expected in ["96 requests", "48 pages", "12 remaining", "--resume"] {
        assert!(reason.contains(expected), "{reason}");
    }
    let sidecar = fs::read(root.join("hub/stars/last-failure-test-account.json")).unwrap();
    assert_eq!(
        facet_json::from_slice::<RefreshReceipt>(&sidecar).unwrap(),
        r
    );
    assert_eq!(r.stored, 4_748);
    assert_eq!(r.newest_starred_at, old.refresh.newest_starred_at);
    assert_eq!(r.last_complete_at, old.refresh.last_complete_at);
    assert!(before == saved(root), "The previous commit changed");
    let witness = fs::read_to_string(root.join("hub/stars/pending-test-account.json")).unwrap();
    assert!(
        !witness.contains("full_name")
            && !witness.contains("description")
            && !witness.contains("etag")
    );
    assert_eq!(witness.matches("\"starred_at\"").count(), 4_747);
    let mut again = replies(SIZE, 60, 0, PAGES);
    again[0] = again[0].replace("org/repo-1\"", "org/live-1\"");
    let (verified, calls) = resume(root, query(None, None), None, again).await;
    assert_eq!(verified.status, RefreshStatus::Complete, "{verified:?}");
    assert_eq!(
        (
            verified.requests,
            verified.resumed_pages,
            verified.rechecked_pages
        ),
        (48, 48, 48)
    );
    assert_eq!(verified.required_requests, Some(48));
    assert_eq!(
        (verified.stored, verified.observed, verified.removed),
        (4_747, 4_747, 1)
    );
    assert_eq!(verified.rate_remaining, Some(12));
    assert_eq!(calls.len(), 48);
    for (request, n) in calls.iter().zip((1..=48).rev()) {
        assert!(request.contains(&format!("&page={n} ")));
        assert!(!request.contains("if-none-match"));
    }
    let current = store.list(&query(None, None)).unwrap();
    assert_eq!(current.refresh, verified);
    assert_eq!(current.records.last().unwrap().full_name, "org/live-1");
    assert!(
        current
            .records
            .iter()
            .map(|row| row.id)
            .eq((1..=4_747).rev())
    );
    assert!(
        current
            .records
            .iter()
            .all(|row| row.observed_at >= verified.started_at)
    );
    let (reused, _) = resume(root, query(None, None), None, vec![]).await;
    assert_eq!((reused.status, reused.requests), (RefreshStatus::Failed, 0));
    assert!(reused.error.unwrap().contains("superseded"));
}

#[tokio::test]
async fn full_budget_reconciles_one_known_removal_from_a_large_account() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed_account(root).await;
    let (r, calls) = run(
        root,
        query(None, None),
        None,
        replies(SIZE, 96, PAGES, PAGES),
    )
    .await;
    assert_eq!(r.status, RefreshStatus::Complete);
    assert_eq!(
        (calls.len(), r.requests, r.pages, r.rechecked_pages),
        (96, 96, 48, 48)
    );
    assert_eq!((r.removed, r.stored, r.observed), (1, 4_747, 4_747));
    for (call, number) in calls.iter().zip((1..=PAGES).chain((1..=PAGES).rev())) {
        assert!(call.contains(&format!("&page={number} ")));
    }
    let list = StarStore::new(root).list(&query(None, None)).unwrap();
    assert_eq!(list.records.len(), 4_747);
    assert!(list.records.iter().map(|row| row.id).eq((1..=4_747).rev()));
    assert_eq!(list.refresh, r);
}

#[tokio::test]
async fn anonymous_empty_result_cannot_erase_a_catalog() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let (r, _) = run(root, query(None, None), None, vec![page(&[], None, "")]).await;
    assert_eq!(r.status, RefreshStatus::VisibilityUnknown);
    assert_eq!((r.http_status, r.stored, r.removed), (Some(200), 2, 0));
    assert!(r.error.unwrap().contains("private profile"));
    assert!(
        before == saved(root),
        "Catalog changed after ambiguous empty response"
    );
}

async fn stage_two(root: &Path) -> RefreshReceipt {
    let (r, _) = run(
        root,
        query(Some(LOGIN), None),
        None,
        vec![batch(101, 1, 3, 1), batch(101, 2, 3, 2)],
    )
    .await;
    r
}

#[tokio::test]
async fn a_first_refresh_can_resume_only_with_the_explicit_source_account() {
    let home = tempdir().unwrap();
    let root = home.path();
    let r = stage_two(root).await;
    assert_eq!(r.required_requests, Some(4));
    assert_eq!(r.rate_remaining, Some(1));
    let folder = root.join("hub/stars");
    assert!(!folder.join("catalog.json").exists());
    let checkpoint = folder.join("pending-test-account.json");
    let raw = fs::read_to_string(&checkpoint).unwrap();
    fs::write(folder.join("pending-other.json"), &raw).unwrap();
    let (wrong_user, _) = resume(root, query(Some("other"), None), None, vec![]).await;
    assert_eq!(wrong_user.requests, 0);
    assert!(wrong_user.error.unwrap().contains("scope"));
    for (bad, reason) in [
        (raw.replace("api.github.com", "elsewhere.invalid"), "scope"),
        (raw.replace("public-anonymous", "private"), "scope"),
        (
            raw.replace(&r.started_at.to_string(), "2001-01-01T00:00:00Z"),
            "expired",
        ),
        (
            raw.replace(&r.started_at.to_string(), "9999-01-01T00:00:00Z"),
            "clock",
        ),
        ("{".to_owned(), "Invalid stars checkpoint"),
    ] {
        assert_ne!(raw, bad);
        fs::write(&checkpoint, bad).unwrap();
        let (failed, _) = resume(root, query(Some(LOGIN), None), None, vec![]).await;
        assert_eq!((failed.status, failed.requests), (RefreshStatus::Failed, 0));
        assert!(failed.error.unwrap().contains(reason));
    }
    fs::write(&checkpoint, raw).unwrap();
    let (limited, _) = resume(root, query(Some(LOGIN), None), Some(1), vec![]).await;
    assert_eq!(limited.requests, 0);
    assert!(limited.error.unwrap().contains("--max-pages"));
    let (fresh, _) = resume(
        root,
        query(Some(LOGIN), None),
        None,
        vec![batch(101, 2, 2, 1), batch(101, 1, 2, 2)],
    )
    .await;
    assert_eq!((fresh.status, fresh.stored), (RefreshStatus::Complete, 101));
    let saved = StarStore::new(root).list(&query(None, None)).unwrap();
    assert_eq!(saved.refresh.user.as_str(), LOGIN);
}

#[tokio::test]
async fn rejects_shifted_first_or_last_page_bad_alias_or_early_retry_and_rechecks_everything() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let r = stage_two(root).await;
    assert_eq!(r.status, RefreshStatus::RateLimited);
    let second = batch(101, 2, 60, 1);
    for (pages, reason) in [
        (vec![batch(102, 2, 60, 1)], "changed"),
        (vec![second.clone(), batch(102, 1, 60, 2)], "changed"),
        (
            vec![second.replace("/user/123/", "/user/987/")],
            "account changed",
        ),
        (vec![response(304, "", "")], "304"),
    ] {
        let (failed, _) = resume(root, query(None, None), None, pages).await;
        assert_eq!(failed.status, RefreshStatus::Failed, "{failed:?}");
        assert!(failed.error.unwrap().contains(reason));
        assert!(before == saved(root));
    }
    let (too_early, _) = resume(root, query(None, None), None, vec![batch(101, 2, 60, 60)]).await;
    assert_eq!(
        (too_early.status, too_early.requests),
        (RefreshStatus::RateLimited, 1)
    );
    assert_eq!(too_early.resume_until, r.resume_until);
    assert!(too_early.error.unwrap().contains("all 2 requests"));
    let (limited, _) = resume(
        root,
        query(None, None),
        None,
        vec![response(429, "Retry-After: 12\r\n", "sensitive error body")],
    )
    .await;
    assert_eq!(
        (limited.status, limited.retry_after_seconds),
        (RefreshStatus::RateLimited, Some(12))
    );
    assert_eq!(limited.resume_until, r.resume_until);
    assert!(limited.error.unwrap().contains("all 2 requests"));
    assert!(before == saved(root));
    let (done, calls) = resume(
        root,
        query(None, None),
        None,
        vec![second, batch(101, 1, 60, 2)],
    )
    .await;
    assert_eq!(done.status, RefreshStatus::Complete);
    assert_eq!(calls.len(), 2);
    assert!(calls[0].contains("&page=2 "));
}

#[tokio::test]
async fn interrupted_verification_never_combines_rechecks_from_multiple_attempts() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let second = batch(101, 2, 60, 2);
    let first = batch(101, 1, 60, 1);
    let (limited, _) = run(
        root,
        query(None, None),
        None,
        vec![
            first.clone(),
            second.clone(),
            second.clone(),
            response(429, "Retry-After: 5\r\n", ""),
        ],
    )
    .await;
    assert_eq!(limited.status, RefreshStatus::RateLimited);
    assert_eq!(
        (limited.pages, limited.rechecked_pages, limited.requests),
        (2, 1, 4)
    );
    assert!(limited.resume_until.is_some());
    assert_eq!(limited.retry_after_seconds, Some(5));
    assert_eq!(limited.rate_remaining, Some(58));
    assert!(limited.rate_reset_unix.is_some());
    let token = CancellationToken::new();
    let (store, thread) = server(
        root,
        vec![second.clone(), "CANCEL".to_owned()],
        Some(token.clone()),
    );
    let _outcome = token
        .cancellable_scope(
            |scope| async move { store.resume(&query(None, None), None, &scope).await },
        )
        .await;
    assert!(token.is_cancelled());
    assert_eq!(thread.join().unwrap().len(), 2);
    assert!(before == saved(root));
    let bytes = fs::read(root.join("hub/stars/last-failure-test-account.json")).unwrap();
    let cancelled: RefreshReceipt = facet_json::from_slice(&bytes).unwrap();
    assert_eq!(cancelled.status, RefreshStatus::Cancelled);
    assert_eq!(cancelled.rechecked_pages, 1);
    let (done, calls) = resume(root, query(None, None), None, vec![second, first]).await;
    assert_eq!(done.status, RefreshStatus::Complete);
    assert_eq!(calls.len(), 2);
    assert!(calls[0].contains("&page=2 "));
}

#[tokio::test]
async fn empty_anonymous_lists_are_ambiguous_even_before_a_first_commit_or_with_a_cutoff() {
    let home = tempdir().unwrap();
    let root = home.path();
    for since in [None, Some("2d")] {
        let (r, _) = run(
            root,
            query(Some(LOGIN), since),
            None,
            vec![page(&[], None, "")],
        )
        .await;
        assert_eq!(r.status, RefreshStatus::VisibilityUnknown);
        assert!(!root.join("hub/stars/catalog.json").exists());
    }
    seed(root).await;
    let before = saved(root);
    let (r, _) = run(
        root,
        query(None, Some("7d")),
        None,
        vec![page(&[], None, "")],
    )
    .await;
    assert_eq!(r.status, RefreshStatus::VisibilityUnknown);
    assert!(before == saved(root));
    let (partial, _) = run(
        root,
        query(None, Some("2099-01-01T00:00:00Z")),
        None,
        vec![batch(1, 1, 60, 1)],
    )
    .await;
    assert_eq!(
        (partial.status, partial.observed, partial.stored),
        (RefreshStatus::Partial, 0, 2)
    );
}

#[tokio::test]
async fn never_offers_a_checkpoint_for_incomplete_partial_or_unwritable_forward_data() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let ticket = root.join("hub/stars/pending-test-account.json");
    let (incomplete, _) = run(root, query(None, None), None, vec![batch(101, 1, 60, 60)]).await;
    assert_eq!(
        (incomplete.status, incomplete.requests),
        (RefreshStatus::RateLimited, 1)
    );
    assert_eq!(incomplete.resume_until, None);
    assert!(!ticket.exists());
    let (partial, _) = run(
        root,
        query(None, Some("2000-01-01T00:00:00Z")),
        None,
        vec![batch(101, 1, 3, 1), batch(101, 2, 3, 2)],
    )
    .await;
    assert_eq!(partial.status, RefreshStatus::RateLimited);
    assert_eq!(partial.resume_until, None);
    assert!(!ticket.exists());
    fs::create_dir(&ticket).unwrap();
    let failed = stage_two(root).await;
    assert_eq!(failed.status, RefreshStatus::RateLimited);
    assert_eq!(failed.resume_until, None);
    assert!(failed.error.unwrap().contains("unable to save"));
    assert!(before == saved(root));
}

#[tokio::test]
async fn migration_only_publishes_after_a_verified_commit() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let old = String::from_utf8(saved(root))
        .unwrap()
        .replace(r#""schema_version":2"#, r#""schema_version":1"#)
        .replace(r#""required_requests":1,"#, "")
        .replace(r#""resumed_pages":0,"#, "")
        .replace(r#""resume_until":null,"#, "")
        .replace(r#""rate_limit":null,"#, "");
    assert!(old.contains(r#""schema_version":1"#) && !old.contains("resumed_pages"));
    fs::write(root.join("hub/stars/catalog.json"), &old).unwrap();
    let store = StarStore::new(root);
    let first = store.list(&query(None, None)).unwrap();
    assert_eq!(first.refresh.required_requests, None);
    let staged = stage_two(root).await;
    assert_eq!(staged.status, RefreshStatus::RateLimited);
    assert!(old.as_bytes() == saved(root));
    let (done, _) = resume(
        root,
        query(None, None),
        None,
        vec![batch(101, 2, 60, 1), batch(101, 1, 60, 2)],
    )
    .await;
    assert_eq!(done.status, RefreshStatus::Complete);
    let current = String::from_utf8(saved(root)).unwrap();
    assert!(current.contains(r#""schema_version":2"#));
    assert_eq!(store.list(&query(None, None)).unwrap().refresh, done);
}

// A private profile can replace any response in a scan, including page 48
// when that is the first request after an hourly reset.
#[tokio::test]
async fn bare_empty_pages_report_uncertain_visibility_in_both_directions_and_on_resume() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let empty = response(200, "", "[]");
    for replies in [
        vec![batch(101, 1, 60, 1), empty.clone()],
        vec![batch(101, 1, 60, 1), batch(101, 2, 60, 2), empty.clone()],
    ] {
        let (receipt, _) = run(root, query(None, None), None, replies).await;
        assert_eq!(
            receipt.status,
            RefreshStatus::VisibilityUnknown,
            "{receipt:?}"
        );
        assert_eq!(receipt.removed, 0);
        assert!(before == saved(root));
    }
    let staged = stage_two(root).await;
    assert!(staged.resume_until.is_some());
    let (hidden, _) = resume(root, query(None, None), None, vec![empty]).await;
    assert_eq!(hidden.status, RefreshStatus::VisibilityUnknown);
    assert_eq!(
        (hidden.requests, hidden.rechecked_pages, hidden.removed),
        (1, 0, 0)
    );
    assert!(hidden.error.unwrap().contains("private profile"));
    let shrunk = response(
        200,
        "Link: <ORIGIN/user/123/starred?sort=created&direction=desc&per_page=100&page=1>; rel=\"prev\"\r\n",
        "[]",
    );
    let (moved, _) = resume(root, query(None, None), None, vec![shrunk]).await;
    assert_eq!(moved.status, RefreshStatus::Failed);
    assert!(moved.error.unwrap().contains("Empty page"));
    assert!(before == saved(root));
}

#[tokio::test]
async fn full_scans_reject_overlapping_pages_before_staging_or_spending_next_window() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    // Adding a star after page 1 moves repo 2 to the head of page 2.
    let (r, calls) = run(
        root,
        query(None, None),
        None,
        vec![batch(101, 1, 3, 1), batch(102, 2, 3, 2)],
    )
    .await;
    assert_eq!(r.status, RefreshStatus::Failed, "{r:?}");
    assert_eq!(calls.len(), 2);
    assert!(r.error.unwrap().contains("page boundary"));
    assert!(r.resume_until.is_none());
    let ticket = root.join("hub/stars/pending-test-account.json");
    assert!(!ticket.exists());
    let good = stage_two(root).await;
    assert!(good.resume_until.is_some());
    let bytes = fs::read_to_string(&ticket).unwrap();
    let duplicate = bytes.replace(r#""id":1,"#, r#""id":2,"#);
    assert_ne!(bytes, duplicate);
    fs::write(ticket, duplicate).unwrap();
    let (bad, _) = resume(root, query(None, None), None, vec![]).await;
    assert_eq!((bad.status, bad.requests), (RefreshStatus::Failed, 0));
    assert!(bad.error.unwrap().contains("page boundary"));
    assert!(before == saved(root));
}

#[tokio::test]
async fn a_deletion_capable_recheck_requires_fresh_pages_even_with_etags() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let (r, calls) = run(
        root,
        query(None, None),
        None,
        vec![
            batch(200, 1, 60, 1),
            batch(200, 2, 60, 2),
            response(304, "", ""),
        ],
    )
    .await;
    assert!(calls.iter().all(|call| !call.contains("if-none-match")));
    assert_eq!((r.status, r.requests), (RefreshStatus::Failed, 3));
    assert!(r.error.unwrap().contains("304"));
    assert!(before == saved(root));
}

#[tokio::test]
async fn omitted_quota_headers_do_not_reset_available_budget_or_erase_reset_time() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = saved(root);
    let last = page(&[row(1, "one", "2023-01-01T00:00:00Z")], None, "");
    let (r, calls) = run(
        root,
        query(None, None),
        None,
        vec![batch(101, 1, 3, 1), last],
    )
    .await;
    assert_eq!(r.status, RefreshStatus::RateLimited, "{r:?}");
    assert_eq!(
        (r.requests, calls.len(), r.required_requests),
        (2, 2, Some(4))
    );
    assert_eq!(r.rate_remaining, Some(2));
    assert!(r.resume_until.is_some() && r.rate_reset_unix.is_some());
    assert!(before == saved(root));
}
