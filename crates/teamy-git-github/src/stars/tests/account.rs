use super::super::HubUserSource;
use super::LOGIN;
use super::NEW;
use super::RefreshStatus;
use super::StarStore;
use super::StarUser;
use super::page;
use super::query;
use super::row;
use super::run;
use super::saved;
use super::seed;
use std::fs;
use std::fs::OpenOptions;
use tempfile::tempdir;

#[tokio::test]
async fn a_configured_login_survives_refreshes_for_other_users() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let store = StarStore::new(root);
    assert_eq!(store.show_user().unwrap().source, HubUserSource::Unset);
    assert!(!root.join("hub").exists());
    seed(root).await;
    assert_eq!(
        store.show_user().unwrap().source,
        HubUserSource::LastRefresh
    );
    let prior = saved(root);
    store
        .set_user(StarUser::parse("Other").unwrap())
        .await
        .unwrap();
    assert_eq!(saved(root), prior);
    let selection = store.bind(&query(None, None)).unwrap();
    assert!(store.snapshot(&selection).unwrap().is_none());
    assert_eq!(
        store.list(&query(Some(LOGIN), None)).unwrap().records.len(),
        2
    );
    let (receipt, requests) = run(
        root,
        query(None, None),
        None,
        vec![page(&[row(3, "other", NEW)], None, "")],
    )
    .await;
    assert!(requests[0].contains("/users/other/starred"));
    assert_eq!(receipt.status, RefreshStatus::Complete);
    seed(root).await;
    let reopened = StarStore::new(root);
    assert_eq!(
        reopened.show_user().unwrap().source,
        HubUserSource::Configured
    );
    assert_eq!(
        reopened
            .list(&query(None, None))
            .unwrap()
            .refresh
            .user
            .as_str(),
        "other"
    );
    reopened
        .set_user(StarUser::parse(LOGIN).unwrap())
        .await
        .unwrap();
    assert_eq!(reopened.list(&selection).unwrap().records[0].id, 3);
}

#[tokio::test]
async fn a_busy_or_malformed_preference_never_chooses_another_account_silently() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let store = StarStore::new(root);
    let chosen = store
        .set_user(StarUser::parse("TeamDman").unwrap())
        .await
        .unwrap();
    assert_eq!(chosen.user.as_ref().unwrap().as_str(), "teamdman");
    assert!(!root.join("hub/stars").exists());
    let lease = OpenOptions::new()
        .write(true)
        .read(true)
        .open(root.join("hub/user.lock"))
        .unwrap();
    lease.try_lock().unwrap();
    let conflict = store
        .set_user(StarUser::parse("other").unwrap())
        .await
        .unwrap_err();
    assert!(conflict.to_string().contains("Another process"));
    assert_eq!(store.show_user().unwrap(), chosen);
    drop(lease);
    fs::write(root.join("hub/user.json"), b"{").unwrap();
    let invalid = store.show_user().unwrap_err();
    assert!(
        invalid
            .to_string()
            .contains("Invalid GitHub login preference")
    );
    assert_eq!(
        store.bind(&query(None, None)).unwrap_err().to_string(),
        invalid.to_string()
    );
    let explicit = store.bind(&query(Some(LOGIN), None)).unwrap();
    assert_eq!(explicit.user().unwrap().as_str(), LOGIN);
}
