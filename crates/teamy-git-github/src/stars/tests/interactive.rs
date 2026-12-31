use super::super::RefreshMode;
use super::super::StarEvent;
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
use super::saved;
use super::scale::batch;
use super::seed;
use super::server;
use std::fs;
use std::fs::OpenOptions;
use std::sync::mpsc;
use std::time::Duration;
use teamy_cancellation::CancellationToken;
use tempfile::tempdir;
use tokio::time::timeout;

fn reset_soon(reply: &str) -> String {
    let (before, after) = reply.split_once("X-RateLimit-Reset: ").unwrap();
    let (_, rest) = after.split_once("\r\n").unwrap();
    format!("{before}X-RateLimit-Reset: FIXTURE_SOON\r\n{rest}")
}

#[tokio::test]
async fn a_single_interactive_import_previews_waits_and_verifies_4761_rows() {
    let home = tempdir().unwrap();
    let root = home.path();
    let replies = (1..=48)
        .map(|p| reset_soon(&batch(4_761, p, 60, p)))
        .chain((1..=48).rev().map(|p| batch(4_761, p, 60, 49 - p)))
        .collect();
    let (store, server) = server(root, replies, None);
    let (send, events) = mpsc::channel();
    let observer = store.with_events(move |event| send.send(event).unwrap());
    let r = timeout(
        Duration::from_secs(30),
        CancellationToken::new().with_async_scope(|scope| async move {
            observer
                .refresh_interactive(&query(Some(LOGIN), None), None, RefreshMode::Update, &scope)
                .await
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        (r.status, r.stored, r.resumed_pages),
        (RefreshStatus::Complete, 4761, 48)
    );
    let calls = server.join().unwrap();
    assert_eq!(calls.len(), 96);
    for (call, page) in calls.iter().zip((1..=48).chain((1..=48).rev())) {
        assert!(call.contains(&format!("&page={page} ")));
    }
    let updates: Vec<_> = events.try_iter().collect();
    assert!(updates.iter().any(|e| matches!(e, StarEvent::Progress(p) if p.stars==100 && p.pages==Some(48) && p.total.is_none())));
    assert!(
        updates
            .iter()
            .any(|e| matches!(e, StarEvent::Progress(p) if p.total==Some(4761) && p.verified==48))
    );
    let preview = updates
        .iter()
        .position(|e| matches!(e, StarEvent::Preview(rows) if rows.len()==4761))
        .unwrap();
    assert!(
        matches!(updates[preview+1], StarEvent::Waiting(w) if w.requests==48 && w.remaining==Some(12) && (1..=2).contains(&w.delay.as_secs()))
    );
    assert_eq!(
        StarStore::new(root)
            .list(&query(None, None))
            .unwrap()
            .records
            .len(),
        4761
    );
}

#[tokio::test]
async fn repeated_updates_only_read_page_one_include_ties_and_keep_unobserved_stars() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let before = StarStore::new(root)
        .list(&query(None, None))
        .unwrap()
        .refresh;
    for n in 0..3 {
        let newest = page(
            &[
                row(3, "new", NEW),
                row(4, "same-instant", NEW),
                row(1, "renamed", TIE),
                row(5, "outside", OLD),
            ],
            Some(2),
            "tag",
        );
        let (store, server) = server(root, vec![newest], None);
        let receipt = CancellationToken::new()
            .with_async_scope(|scope| async move {
                // List display filters never change the refresh boundary.
                store
                    .refresh_interactive(
                        &query(None, Some("2099-01-01T00:00:00Z")),
                        None,
                        RefreshMode::Update,
                        &scope,
                    )
                    .await
            })
            .await
            .unwrap();
        assert_eq!(server.join().unwrap().len(), 1);
        assert_eq!(
            (
                receipt.status,
                receipt.requests,
                receipt.removed,
                receipt.stored
            ),
            (RefreshStatus::Partial, 1, 0, 4)
        );
        assert_eq!(
            receipt.since.unwrap().to_string(),
            if n == 0 { TIE } else { NEW }
        );
        assert_eq!(receipt.last_complete_at, before.last_complete_at);
    }
    let list = StarStore::new(root).list(&query(None, None)).unwrap();
    assert_eq!(
        list.records.iter().map(|r| r.id).collect::<Vec<_>>(),
        [3, 4, 1, 2]
    );
    assert_eq!(list.records[2].full_name, "org/renamed");
}

#[tokio::test]
async fn quota_wait_is_cancellable_releases_the_lease_and_keeps_the_checkpoint() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let original = saved(root);
    let token = CancellationToken::new();
    let stop = token.clone();
    let (store, handler) = server(root, vec![batch(101, 1, 3, 1), batch(101, 2, 3, 2)], None);
    let lease_path = root.join("hub/stars/refresh.lock");
    let observer = store.with_events(move |event| {
        if let StarEvent::Waiting(wait) = event {
            assert!(wait.delay.as_secs() > 3500);
            let lease = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&lease_path)
                .unwrap();
            lease.try_lock().unwrap();
            stop.request_cancel("esc");
        }
    });
    let cancelled = timeout(
        Duration::from_secs(5),
        token.cancellable_scope(|scope| async move {
            observer
                .refresh_interactive(&query(None, None), None, RefreshMode::Refresh, &scope)
                .await
        }),
    )
    .await
    .unwrap();
    assert!(
        cancelled
            .unwrap_err()
            .to_string()
            .to_lowercase()
            .contains("cancel")
    );
    assert!(token.is_cancelled());
    assert_eq!(handler.join().unwrap().len(), 2);
    assert_eq!(saved(root), original);
    let failure = root.join("hub/stars/last-failure-test-account.json");
    let mut pending: RefreshReceipt = facet_json::from_slice(&fs::read(&failure).unwrap()).unwrap();
    pending.rate_reset_unix = Some(1);
    fs::write(failure, facet_json::to_string(&pending).unwrap()).unwrap();
    let (store, handler) = server(root, vec![batch(101, 2, 60, 1), batch(101, 1, 60, 2)], None);
    let verified = CancellationToken::new()
        .with_async_scope(|scope| async move {
            store
                .refresh_interactive(&query(None, None), None, RefreshMode::Update, &scope)
                .await
        })
        .await
        .unwrap();
    assert_eq!((verified.resumed_pages, verified.stored), (2, 101));
    let calls = handler.join().unwrap();
    assert_eq!(calls.len(), 2);
    assert!(calls[0].contains("&page=2 "));
}

#[tokio::test]
async fn honors_retry_after_on_secondary_limit_and_stops_if_a_pass_cannot_fit() {
    let home = tempdir().unwrap();
    let root = home.path();
    let denied = response(429, "Retry-After: 1\r\n", "private error");
    let (store, handler) = server(root, vec![denied, batch(1, 1, 60, 1)], None);
    let (tx, rx) = mpsc::channel();
    let observer = store.with_events(move |event| tx.send(event).unwrap());
    let complete = timeout(
        Duration::from_secs(5),
        CancellationToken::new().with_async_scope(|scope| async move {
            observer
                .refresh_interactive(
                    &query(Some(LOGIN), None),
                    None,
                    RefreshMode::Refresh,
                    &scope,
                )
                .await
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(complete.status, RefreshStatus::Complete);
    assert_eq!(handler.join().unwrap().len(), 2);
    assert!(
        rx.try_iter()
            .any(|e| matches!(e,StarEvent::Waiting(w) if w.delay==Duration::from_secs(1)))
    );
    let before = saved(root);
    let (store, handler) = server(root, vec![batch(101, 1, 1, 1)], None);
    let limited = timeout(
        Duration::from_secs(5),
        CancellationToken::new().with_async_scope(|scope| async move {
            store
                .refresh_interactive(&query(None, None), None, RefreshMode::Refresh, &scope)
                .await
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(limited.status, RefreshStatus::RateLimited);
    assert_eq!(handler.join().unwrap().len(), 1);
    assert_eq!(saved(root), before);
}

#[tokio::test]
async fn a_stale_advisory_checkpoint_does_not_trap_a_picker() {
    for missing in [true, false] {
        let home = tempdir().unwrap();
        let root = home.path();
        seed(root).await;
        let (pending, _) = super::run(
            root,
            query(None, None),
            None,
            vec![batch(101, 1, 3, 1), batch(101, 2, 3, 2)],
        )
        .await;
        assert!(pending.resume_until.is_some());
        let path = root.join("hub/stars/pending-test-account.json");
        if missing {
            fs::rename(&path, path.with_extension("old")).unwrap();
        } else {
            fs::write(&path, "{incomplete").unwrap();
        }

        let (store, handler) = server(root, vec![page(&[row(10, "recent", NEW)], None, "")], None);
        let fresh = timeout(
            Duration::from_secs(5),
            CancellationToken::new().with_async_scope(|scope| async move {
                store
                    .refresh_interactive(&query(None, None), None, RefreshMode::Update, &scope)
                    .await
            }),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(handler.join().unwrap().len(), 1);
        assert_eq!((fresh.status, fresh.stored), (RefreshStatus::Partial, 3));
        assert_eq!(fresh.since.unwrap().to_string(), TIE);
        let (store, handler) = server(root, vec![], None);
        let strict = CancellationToken::new()
            .with_async_scope(|scope| async move {
                store
                    .refresh_interactive(&query(None, None), None, RefreshMode::Resume, &scope)
                    .await
            })
            .await
            .unwrap();
        assert_eq!(handler.join().unwrap(), Vec::<String>::new());
        assert_eq!((strict.status, strict.requests), (RefreshStatus::Failed, 0));
        assert!(strict.error.unwrap().contains("checkpoint"));
    }
}

#[tokio::test]
async fn a_picker_can_restart_verification_after_cancelling_a_previous_resume() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let original = saved(root);
    let (pending, _) = super::run(
        root,
        query(None, None),
        None,
        vec![batch(101, 1, 3, 1), batch(101, 2, 3, 2)],
    )
    .await;
    assert!(pending.resume_until.is_some());
    let token = CancellationToken::new();
    let (store, handler) = server(
        root,
        vec![batch(101, 2, 60, 1), "CANCEL".to_owned()],
        Some(token.clone()),
    );
    let _result = token
        .cancellable_scope(
            |scope| async move { store.resume(&query(None, None), None, &scope).await },
        )
        .await;
    assert!(token.is_cancelled());
    assert_eq!(handler.join().unwrap().len(), 2);
    assert_eq!(saved(root), original);

    let (store, handler) = server(root, vec![batch(101, 2, 60, 1), batch(101, 1, 60, 2)], None);
    let finished = timeout(
        Duration::from_secs(5),
        CancellationToken::new().with_async_scope(|scope| async move {
            store
                .refresh_interactive(&query(None, None), None, RefreshMode::Update, &scope)
                .await
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!((finished.resumed_pages, finished.stored), (2, 101));
    let calls = handler.join().unwrap();
    assert_eq!(calls.len(), 2);
    assert!(calls[0].contains("&page=2 "));
}
#[test]
fn two_primary_windows_fit_after_a_secondary_limit_and_clock_skew_backs_off() {
    use super::super::StarTime;
    use super::super::StarUser;
    use super::super::interactive::retry_delay;

    let now = StarTime::try_from("2026-12-31T04:27:00Z".to_owned()).unwrap();
    let mut receipt = RefreshReceipt::begin(StarUser::parse(LOGIN).unwrap(), None);
    receipt.status = RefreshStatus::RateLimited;
    receipt.http_status = Some(429);
    receipt.rate_limit = Some(60);
    receipt.rate_remaining = Some(0);
    receipt.rate_reset_unix = Some(now.unix() + 3600);
    let first = retry_delay(&receipt, 0, now, 0, false).unwrap();
    assert_eq!(first, 3601);

    // The next window starts a full scan. The saved witness has its own
    // two-hour deadline measured from that new scan.
    let next = StarTime::try_from("2026-12-31T05:27:01Z".to_owned()).unwrap();
    receipt.pages = 48;
    receipt.http_status = Some(200);
    receipt.rate_remaining = Some(12);
    receipt.required_requests = Some(96);
    receipt.rate_reset_unix = Some(next.unix() + 3600);
    receipt.resume_until = Some(next.resume_deadline());
    assert_eq!(
        retry_delay(&receipt, 2, next, first + 60, false),
        Some(3601)
    );
    receipt.rate_reset_unix = Some(next.unix() - 3);
    assert_eq!(retry_delay(&receipt, 0, next, 0, false), Some(5));
    assert_eq!(retry_delay(&receipt, 2, next, 0, false), Some(20));
    assert_eq!(retry_delay(&receipt, 0, next, 0, true), Some(0));
    receipt.rate_reset_unix = Some(next.unix() + 7200);
    assert_eq!(retry_delay(&receipt, 1, next, 0, false), None);
    // Neither an unpublishable witness nor a known impossible budget
    // can be repaired by sitting at the prompt waiting for a reset.
    receipt.resume_until = None;
    receipt.rate_limit = Some(5000);
    assert_eq!(retry_delay(&receipt, 0, next, 0, false), None);
}

#[tokio::test]
async fn a_durable_checkpoint_survives_a_missing_or_damaged_diagnostic() {
    for missing in [true, false] {
        let home = tempdir().unwrap();
        let root = home.path();
        let (pending, _) = super::run(
            root,
            query(Some(LOGIN), None),
            None,
            vec![batch(101, 1, 3, 1), batch(101, 2, 3, 2)],
        )
        .await;
        assert!(pending.resume_until.is_some());
        let path = root.join("hub/stars/last-failure-test-account.json");
        if missing {
            fs::rename(&path, path.with_extension("old")).unwrap();
        } else {
            fs::write(path, "{broken").unwrap();
        }
        let (store, handler) = server(root, vec![batch(101, 2, 60, 1), batch(101, 1, 60, 2)], None);
        let selected = timeout(
            Duration::from_secs(5),
            CancellationToken::new().with_async_scope(|scope| async move {
                store
                    .refresh_interactive(
                        &query(Some(LOGIN), None),
                        None,
                        RefreshMode::Update,
                        &scope,
                    )
                    .await
            }),
        )
        .await
        .unwrap()
        .unwrap();
        let requests = handler.join().unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].contains("&page=2 "));
        assert_eq!((selected.resumed_pages, selected.stored), (2, 101));
    }
}

#[tokio::test]
async fn unusable_checkpoint_quota_hint_does_not_stall_recent_updates() {
    let home = tempdir().unwrap();
    let root = home.path();
    seed(root).await;
    let (mut limited, _) = super::run(
        root,
        query(None, None),
        None,
        vec![batch(101, 1, 3, 1), batch(101, 2, 3, 2)],
    )
    .await;
    limited.rate_reset_unix = Some(limited.resume_until.unwrap().unix() + 60);
    fs::write(
        root.join("hub/stars/last-failure-test-account.json"),
        facet_json::to_string(&limited).unwrap(),
    )
    .unwrap();
    let (store, handler) = server(root, vec![page(&[row(3, "recent", NEW)], None, "")], None);
    let result = timeout(
        Duration::from_secs(5),
        CancellationToken::new().with_async_scope(|scope| async move {
            store
                .refresh_interactive(&query(None, None), None, RefreshMode::Update, &scope)
                .await
        }),
    )
    .await
    .unwrap()
    .unwrap();
    let calls = handler.join().unwrap();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].contains("&page=1 "));
    assert_eq!((result.status, result.stored), (RefreshStatus::Partial, 3));
}
