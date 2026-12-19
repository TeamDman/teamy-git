use std::fs;
use std::path::Path;
use std::slice;
use std::sync::Barrier;
use std::thread;
use teamy_git::domain::*;
use teamy_git::gui::ReviewWindowState;
use teamy_git::operations::*;
use teamy_git::paths::AppHome;
use teamy_git::store::*;
use teamy_git::window_ipc::ReviewAction;
use teamy_git_fixtures as fixtures;
use tempfile::TempDir;

const SECRET: &str = "private body 🦀";
const QUOTE: &str = "private quote";
const RAW: &str = "source-only";
const FIRST: &str = "a/readme.md";
const OTHER: &str = "b/deep/second.txt";

fn commit(root: &Path) -> GitObjectId {
    GitObjectId::parse(fixtures::commit(root)).unwrap()
}

fn fixture() -> (TempDir, SessionStore, ReviewOpenReport) {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    fs::create_dir(&repo).unwrap();
    fixtures::init(&repo);
    fs::write(repo.join("deleted"), "gone\n").unwrap();
    let base = commit(&repo);
    fs::remove_file(repo.join("deleted")).unwrap();
    fs::create_dir_all(repo.join("a")).unwrap();
    fs::create_dir_all(repo.join("b/deep")).unwrap();
    fs::write(repo.join(FIRST), format!("{RAW} context-only\n")).unwrap();
    fs::write(repo.join(OTHER), "second\n").unwrap();
    fs::write(repo.join("binary"), [0, 1, 2]).unwrap();
    fs::write(repo.join("invalid"), [255, 254]).unwrap();
    let head = commit(&repo);
    let store = SessionStore::new(AppHome(root.path().join("durable")));
    assert_eq!(store.list_session_ids().unwrap(), []);
    let opened = ReviewOpenOperation::execute(
        &store,
        ReviewOpenRequest {
            repo_path: repo,
            base,
            merge_base: None,
            head,
            remote_url: None,
            pr_number: None,
            session_id: None,
            view_id: None,
        },
    )
    .unwrap();
    assert_eq!(opened.file_count, 5);
    (root, store, opened)
}

fn path(name: &str) -> RepoRelativePath {
    RepoRelativePath::parse(name).unwrap()
}
fn files(store: &SessionStore, id: &SessionId) -> Vec<ChangedFileReport> {
    FilesListOperation::execute(
        store,
        FilesListRequest {
            session_id: id.clone(),
        },
    )
    .unwrap()
    .files
}
fn create_request(store: &SessionStore, id: &SessionId) -> DraftCreateRequest {
    let first = files(store, id).remove(0);
    assert_eq!(first.path, path(FIRST));
    assert!(first.anchorable);
    DraftCreateRequest {
        session_id: id.clone(),
        path: first.path,
        side: DiffSide::Head,
        blob_id: first.head_blob_id.unwrap(),
        byte_range: ByteRange::new(0, RAW.len()).unwrap(),
        rendered_quote: Some(QUOTE.into()),
        body: SECRET.into(),
        expected_revision: Revision::INITIAL,
    }
}
fn create(store: &SessionStore, id: &SessionId) -> DraftCreateReport {
    DraftCreateOperation::execute(store, create_request(store, id)).unwrap()
}
fn get(store: &SessionStore, created: &DraftCreateReport) -> DraftDetail {
    DraftGetOperation::execute(
        store,
        DraftGetRequest {
            session_id: created.session_id.clone(),
            draft_id: created.draft.draft_id.clone(),
        },
    )
    .unwrap()
}
fn show(store: &SessionStore, id: &SessionId, view: &ViewId) -> ViewShowReport {
    ViewShowOperation::execute(
        store,
        ViewShowRequest {
            session_id: id.clone(),
            view_id: view.clone(),
        },
    )
    .unwrap()
}
fn select(store: &SessionStore, view: &ViewShowReport, name: &str) -> ViewShowReport {
    ViewSelectFileOperation::execute(
        store,
        ViewSelectFileRequest {
            session_id: view.session_id.clone(),
            view_id: view.view_id.clone(),
            path: path(name),
            expected_revision: view.view_revision,
        },
    )
    .unwrap()
}
fn hide(store: &SessionStore, view: &ViewShowReport) -> ViewShowReport {
    ViewSetExplorerOperation::execute(
        store,
        ViewSetExplorerRequest {
            session_id: view.session_id.clone(),
            view_id: view.view_id.clone(),
            visible: false,
            expected_revision: view.view_revision,
        },
    )
    .unwrap()
}

#[test]
fn restart_preserves_layout_anchor_and_updated_body() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let initial = show(&store, id, &opened.view_id);
    assert_eq!(initial.selected_file, Some(path(FIRST)));
    assert_eq!(initial.render_mode, RenderMode::RenderedMarkdown);
    assert_eq!(initial.expanded_dirs, [path("a")]);
    let selected = select(&store, &initial, OTHER);
    let hidden = hide(&store, &selected);
    let layout = ViewSetRenderModeOperation::execute(
        &store,
        ViewSetRenderModeRequest {
            session_id: id.clone(),
            view_id: opened.view_id.clone(),
            expected_revision: hidden.view_revision,
            render_mode: RenderMode::PlainSource,
        },
    )
    .unwrap();
    assert!(!layout.explorer_visible);
    assert_eq!(layout.selected_file, Some(path(OTHER)));
    assert_eq!(layout.expanded_dirs, [path("a"), path("b"), path("b/deep")]);
    let created = create(&store, id);
    let original = get(&store, &created);
    let updated = DraftUpdateOperation::execute(
        &store,
        DraftUpdateRequest {
            session_id: id.clone(),
            draft_id: created.draft.draft_id.clone(),
            expected_revision: created.session_revision,
            body: " edited 🦀\n".into(),
        },
    )
    .unwrap();
    let detail = get(&store, &created);
    assert_eq!(detail.body, " edited 🦀\n");
    assert_eq!(detail.anchor, original.anchor);
    assert_eq!(detail.anchor.raw_source_slice, RAW);
    assert_eq!(detail.session_revision.value(), 3);
    assert_eq!(updated.session_revision, detail.session_revision);
    let home = store.app_home().clone();
    drop(store);
    let fresh = SessionStore::new(home);
    assert_eq!(get(&fresh, &created), detail);
    assert_eq!(
        show(&fresh, id, &opened.view_id),
        ViewShowReport {
            session_revision: detail.session_revision,
            ..layout
        }
    );
    let deleted = DraftDeleteOperation::execute(
        &fresh,
        DraftDeleteRequest {
            session_id: id.clone(),
            draft_id: detail.draft_id,
            expected_revision: detail.session_revision,
        },
    )
    .unwrap();
    assert_eq!(deleted.session_revision.value(), 4);
    assert_eq!(fresh.load_session(id).unwrap().drafts, []);
}

fn race<T: Send>(entity: &str, run: impl Fn(usize) -> Result<T, OperationError> + Sync) -> T {
    let barrier = Barrier::new(6);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..6)
            .map(|index| {
                let run = &run;
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    run(index)
                })
            })
            .collect();
        let mut winner = None;
        for handle in handles {
            match handle.join().unwrap() {
                Ok(value) => assert!(winner.replace(value).is_none()),
                Err(OperationError::Store(StoreError::RevisionConflict {
                    entity: kind,
                    expected,
                    actual,
                    ..
                })) => {
                    assert_eq!(kind, entity);
                    assert_eq!(expected, Revision::INITIAL);
                    assert_eq!(actual.value(), 2);
                }
                Err(error) => panic!("unexpected failure {error:?}"),
            }
        }
        winner.unwrap()
    })
}

#[test]
fn concurrent_session_and_view_writes_each_have_one_winner() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let request = create_request(&store, id);
    let (winner, index) = race("session", |i| {
        DraftCreateOperation::execute(
            &store,
            DraftCreateRequest {
                body: format!("writer {i}"),
                ..request.clone()
            },
        )
        .map(|report| (report, i))
    });
    assert_eq!(get(&store, &winner).body, format!("writer {index}"));
    assert_eq!(store.load_session(id).unwrap().drafts.len(), 1);
    let layout = race("view", |i| {
        ViewSelectFileOperation::execute(
            &store,
            ViewSelectFileRequest {
                session_id: id.clone(),
                view_id: opened.view_id.clone(),
                path: path(if i % 2 == 0 { OTHER } else { FIRST }),
                expected_revision: opened.view_revision,
            },
        )
    });
    assert_eq!(layout.view_revision.value(), 2);
    assert_eq!(show(&store, id, &opened.view_id), layout);
}

#[test]
fn corrupt_and_future_sessions_are_never_replaced() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let target = store.session_file_path(id);
    for (future, json) in [
        (true, r#"{"extra":[{"field":true}],"schema_version":99}"#),
        (false, r#"{"schema_version":1,"drafts":["#),
        (false, "{"),
    ] {
        fs::write(&target, json).unwrap();
        for error in [
            store.load_session(id).unwrap_err(),
            store
                .mutate_session(id, Revision::INITIAL, |_| -> Result<(), StoreError> {
                    panic!("invalid session reached callback")
                })
                .unwrap_err(),
        ] {
            if future {
                assert!(
                    matches!(
                        error,
                        StoreError::UnsupportedSchemaVersion {
                            found: 99,
                            supported: 1,
                            ..
                        }
                    ),
                    "{error:?}"
                );
            } else {
                assert!(matches!(error, StoreError::CorruptFile { .. }));
            }
            assert_eq!(fs::read(&target).unwrap(), json.as_bytes());
        }
    }
}

#[test]
fn failed_writes_and_leftover_staging_files_preserve_commit() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let target = store.session_file_path(id);
    let original = fs::read(&target).unwrap();
    let stage = target.with_file_name("session.json.123.0000000000000000.tmp");
    AtomicFileWriter::write_new_exclusive(&stage, b"partial").unwrap();
    assert!(matches!(
        AtomicFileWriter::write_new_exclusive(&target, b"bad"),
        Err(StoreError::AlreadyExists { .. })
    ));
    assert_eq!(store.load_session(id).unwrap().revision, Revision::INITIAL);
    assert!(matches!(
        store.mutate_session(id, Revision::INITIAL, |s| {
            s.schema_version = 0;
            Ok(())
        }),
        Err(StoreError::Validation { .. })
    ));
    #[cfg(windows)]
    check_blocked_replace(&target);
    assert_eq!(fs::read(&target).unwrap(), original);
    assert_eq!(fs::read(&stage).unwrap(), b"partial");
    assert_eq!(
        fs::read_dir(target.parent().unwrap())
            .unwrap()
            .filter(|entry| entry
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp"))
            .count(),
        1
    );
}

#[test]
fn two_layouts_share_drafts_and_reuse_tabs() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let first = show(&store, id, &opened.view_id);
    let other = ViewOpenOperation::execute(
        &store,
        ViewOpenRequest {
            session_id: id.clone(),
            view_id: ViewId::parse("second").unwrap(),
        },
    )
    .unwrap();
    let hidden = hide(&store, &other);
    let selected = select(&store, &hidden, OTHER);
    assert_eq!(selected.open_tabs, [path(FIRST), path(OTHER)]);
    assert_eq!(show(&store, id, &opened.view_id), first);
    let (scrolled, ()) = store
        .mutate_view(id, &other.view_id, selected.view_revision, |view| {
            view.scroll_anchor = Some(ScrollAnchor {
                block_index: 1,
                byte_offset: None,
            });
            Ok(())
        })
        .unwrap();
    let focused = select(
        &store,
        &ViewShowReport {
            view_revision: scrolled.revision,
            ..selected
        },
        FIRST,
    );
    assert_eq!(focused.open_tabs, [path(FIRST), path(OTHER)]);
    assert_eq!(focused.selected_file, Some(path(FIRST)));
    assert_eq!(focused.scroll_anchor, None);
    let created = create(&store, id);
    for view in [&first, &focused] {
        let current = show(&store, id, &view.view_id);
        assert_eq!(current.session_revision, created.session_revision);
        assert_eq!(current.view_revision, view.view_revision);
        let drafts = DraftListOperation::execute(
            &store,
            DraftListRequest {
                session_id: current.session_id,
            },
        )
        .unwrap();
        assert_eq!(drafts.drafts, slice::from_ref(&created.draft));
    }
}

#[test]
fn same_blob_under_new_comparison_is_stale_and_preserved() {
    let (root, store, opened) = fixture();
    let id = &opened.session_id;
    let created = create(&store, id);
    let before = store.load_session(id).unwrap();
    let repo = root.path().join("repo");
    fs::write(repo.join(OTHER), "third\n").unwrap();
    let head = commit(&repo);
    let result = SessionUpdateComparisonOperation::execute(
        &store,
        SessionUpdateComparisonRequest {
            session_id: id.clone(),
            base: opened.comparison.base,
            merge_base: None,
            head,
            expected_revision: created.session_revision,
        },
    )
    .unwrap();
    assert_eq!(created.draft.lines, Some(LineRange::new(1, 1).unwrap()));
    assert_eq!(result.drafts[0].lines, None);
    assert_eq!(get(&store, &created).lines, None);
    assert_eq!(
        result.drafts[0].staleness,
        DraftStaleness::StaleComparisonChanged
    );
    assert_eq!(
        files(&store, id)[0].head_blob_id.as_ref(),
        Some(&created.draft.blob_id)
    );
    assert_eq!(
        get(&store, &created).staleness,
        DraftStaleness::StaleComparisonChanged
    );
    assert_eq!(store.load_session(id).unwrap().drafts, before.drafts);
}

#[test]
fn only_explicit_detail_discloses_private_text() {
    let (_root, store, opened) = fixture();
    let id = opened.session_id;
    let request = create_request(&store, &id);
    let debug = format!("{request:?}");
    let created = DraftCreateOperation::execute(&store, request).unwrap();
    let stored = store.load_session(&id).unwrap().drafts.remove(0);
    let detail = get(&store, &created);
    let list = SessionListOperation::execute(&store).unwrap();
    assert_eq!(list.sessions[0].draft_count, 1);
    let session = SessionShowOperation::execute(
        &store,
        SessionShowRequest {
            session_id: id.clone(),
        },
    )
    .unwrap();
    let drafts = DraftListOperation::execute(
        &store,
        DraftListRequest {
            session_id: id.clone(),
        },
    )
    .unwrap();
    let update = DraftUpdateRequest {
        session_id: id,
        draft_id: stored.draft_id.clone(),
        body: SECRET.into(),
        expected_revision: created.session_revision,
    };
    let debug_update = format!("{update:?}");
    let updated = DraftUpdateOperation::execute(&store, update).unwrap();
    for output in [
        facet_json::to_string(&list).unwrap(),
        facet_json::to_string(&session).unwrap(),
        facet_json::to_string(&drafts).unwrap(),
        facet_json::to_string(&created).unwrap(),
        facet_json::to_string(&updated).unwrap(),
        format!("{stored:?}"),
        format!("{detail:?}"),
        debug,
        debug_update,
    ] {
        for private in [SECRET, QUOTE, RAW, "context-only"] {
            assert!(!output.contains(private));
        }
    }
    assert!(format!("{stored:?}").contains(&format!("<redacted: {} bytes>", SECRET.len())));
    assert_eq!(detail.body, SECRET);
    assert_eq!(detail.anchor.rendered_quote, QUOTE);
    assert_eq!(detail.anchor.raw_source_slice, RAW);
}

#[test]
fn rejects_unanchorable_files_and_invalid_input_without_mutation() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let original = store.load_session(id).unwrap();
    let request = create_request(&store, id);
    let mut rejected = 0;
    for file in files(&store, id).into_iter().filter(|f| !f.anchorable) {
        let blob_id = file.head_blob_id.or(file.base_blob_id).unwrap();
        let error = DraftCreateOperation::execute(
            &store,
            DraftCreateRequest {
                path: file.path,
                blob_id,
                ..request.clone()
            },
        )
        .unwrap_err();
        assert!(matches!(
            error,
            OperationError::InvalidInput { .. } | OperationError::Anchor(_)
        ));
        rejected += 1;
    }
    assert_eq!(rejected, 3);
    for invalid in [
        DraftCreateRequest {
            body: " \n".into(),
            ..request.clone()
        },
        DraftCreateRequest {
            rendered_quote: Some(String::new()),
            ..request.clone()
        },
        DraftCreateRequest {
            blob_id: BlobId::parse("1".repeat(40)).unwrap(),
            ..request.clone()
        },
        DraftCreateRequest {
            byte_range: ByteRange::new(0, 999).unwrap(),
            ..request
        },
    ] {
        DraftCreateOperation::execute(&store, invalid).unwrap_err();
    }
    assert_eq!(store.load_session(id).unwrap(), original);
}

#[test]
fn missing_session_or_view_reads_do_not_create_lock_directories() {
    let (_root, store, opened) = fixture();
    let missing_session = SessionId::parse("nonexistent-session").unwrap();
    let missing_view = ViewId::parse("nonexistent-view").unwrap();
    assert!(matches!(
        store.load_session(&missing_session),
        Err(StoreError::NotFound { .. })
    ));
    assert!(matches!(
        store.mutate_session(&missing_session, Revision::INITIAL, |_| Ok(())),
        Err(StoreError::NotFound { .. })
    ));
    assert!(
        !store
            .session_file_path(&missing_session)
            .parent()
            .unwrap()
            .exists()
    );
    assert!(matches!(
        store.load_view(&opened.session_id, &missing_view),
        Err(StoreError::NotFound { .. })
    ));
    assert!(
        !store
            .view_file_path(&opened.session_id, &missing_view)
            .with_extension("lock")
            .exists()
    );
}

#[test]
fn view_versions_and_invalid_ratios_fail_closed() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let view = &opened.view_id;
    let target = store.view_file_path(id, view);
    let original = fs::read(&target).unwrap();
    let initial = store.load_view(id, view).unwrap();
    assert!(matches!(
        store.create_view(&initial),
        Err(StoreError::AlreadyExists { .. })
    ));
    assert!(matches!(
        store.create_session(&store.load_session(id).unwrap(), &initial),
        Err(StoreError::AlreadyExists { .. })
    ));
    for (explorer_ratio, comments_ratio) in [
        (f64::NAN, 0.2),
        (0.2, f64::INFINITY),
        (0.09, 0.2),
        (0.2, 0.14),
        (0.51, 0.2),
        (0.2, 0.51),
        (0.45, 0.45),
    ] {
        let result = store.mutate_view(id, view, initial.revision, |v| {
            v.split_ratios = ViewSplitRatios {
                explorer_ratio,
                comments_ratio,
                ..ViewSplitRatios::default()
            };
            Ok(())
        });
        assert!(matches!(result, Err(StoreError::Validation { .. })));
        assert_eq!(fs::read(&target).unwrap(), original);
    }
    let future = br#"{"schema_version":99,"new":true}"#;
    fs::write(&target, future).unwrap();
    assert!(matches!(
        store.load_view(id, view),
        Err(StoreError::UnsupportedSchemaVersion { found: 99, .. })
    ));
    assert!(matches!(
        store.mutate_view(id, view, initial.revision, |_| Ok(())),
        Err(StoreError::UnsupportedSchemaVersion { found: 99, .. })
    ));
    assert_eq!(fs::read(&target).unwrap(), future);
}

#[test]
fn shared_blob_validation_keeps_order_and_rechecks_every_range() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let first = create(&store, id);
    let initial = first.draft;
    let other = files(&store, id)
        .into_iter()
        .find(|f| f.path.as_str() == OTHER)
        .unwrap();
    let second = DraftCreateOperation::execute(
        &store,
        DraftCreateRequest {
            path: path(OTHER),
            blob_id: other.head_blob_id.unwrap(),
            byte_range: ByteRange::new(0, 5).unwrap(),
            expected_revision: first.session_revision,
            ..create_request(&store, id)
        },
    )
    .unwrap();
    let third = DraftCreateOperation::execute(
        &store,
        DraftCreateRequest {
            expected_revision: second.session_revision,
            ..create_request(&store, id)
        },
    )
    .unwrap();
    store
        .mutate_session(id, third.session_revision, |session| {
            session.drafts[2].anchor.raw_source_slice.clear();
            Ok(())
        })
        .unwrap();
    let list = DraftListOperation::execute(
        &store,
        DraftListRequest {
            session_id: id.clone(),
        },
    )
    .unwrap();
    assert_eq!(list.drafts[0], initial);
    assert_eq!(list.drafts[1], second.draft);
    assert_eq!(list.drafts[2].draft_id, third.draft.draft_id);
    assert_eq!(list.drafts[2].staleness, DraftStaleness::StaleRangeInvalid);
    assert!(list.drafts[2].lines.is_none());
}

#[test]
fn staleness_distinguishes_missing_blob_and_range_changes() {
    use teamy_git::git_review::GitReviewReader;
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    create(&store, id);
    let saved = store.load_session(id).unwrap();
    let reader = GitReviewReader::open(Path::new(&saved.source.repo_path)).unwrap();
    let files = reader.list_changed_files(&saved.comparison).unwrap();
    let mut draft = saved.drafts[0].clone();
    let evaluate = |draft: &StoredDraft, files: &[ChangedFile]| {
        DraftStalenessEvaluator::evaluate(draft, &saved.comparison, files, Some(&reader))
    };
    assert_eq!(evaluate(&draft, &files), DraftStaleness::Fresh);
    assert_eq!(evaluate(&draft, &[]), DraftStaleness::StaleFileMissing);
    draft.anchor.raw_source_slice.clear();
    assert_eq!(evaluate(&draft, &files), DraftStaleness::StaleRangeInvalid);
    draft.anchor.blob_id = BlobId::parse("a".repeat(40)).unwrap();
    assert_eq!(evaluate(&draft, &files), DraftStaleness::StaleBlobChanged);
    for duplicate in [true, false] {
        let error = store
            .mutate_session(id, saved.revision, |session| {
                if duplicate {
                    session.drafts.push(session.drafts[0].clone());
                } else {
                    session.drafts[0].anchor.byte_range.end = 0;
                }
                Ok(())
            })
            .unwrap_err();
        assert!(matches!(error, StoreError::Validation { .. }));
        assert_eq!(store.load_session(id).unwrap(), saved);
    }
}

#[cfg(windows)]
fn check_blocked_replace(target: &Path) {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    let _guard = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(target)
        .unwrap();
    assert!(matches!(
        AtomicFileWriter::replace_atomically(target, b"bad"),
        Err(StoreError::Io { .. })
    ));
}

#[test]
fn a_markdown_view_uses_source_for_code_and_keeps_its_preview_preference() {
    let (_root, store, opened) = fixture();
    let mut state = ReviewWindowState::load(store, opened.session_id, opened.view_id).unwrap();
    assert_eq!(state.view.render_mode, RenderMode::RenderedMarkdown);
    state
        .select_file(RepoRelativePath::parse(OTHER).unwrap(), None)
        .unwrap();
    let doc = state.document.as_ref().unwrap();
    assert_eq!(doc.render_mode, RenderMode::PlainSource);
    let line = &doc.source_diff.as_ref().unwrap().lines[0];
    let anchor = doc
        .build_anchor(
            state.session.source.clone(),
            state.session.comparison.clone(),
            line.head_line.unwrap() - 1,
            0..line.text.chars().count(),
        )
        .unwrap();
    assert_eq!(Some(anchor.byte_range), line.head_bytes);
    assert_eq!(anchor.raw_source_slice, "second");

    state
        .select_file(RepoRelativePath::parse("deleted").unwrap(), None)
        .unwrap();
    let deleted = state.document.as_ref().unwrap();
    let removed = &deleted.source_diff.as_ref().unwrap().lines[0];
    assert!(removed.head_line.is_none());
    assert_eq!(removed.text, "gone");
    let anchor = deleted
        .build_source_anchor(
            state.session.source.clone(),
            state.session.comparison.clone(),
            DiffSide::Base,
            removed.base_bytes.unwrap(),
        )
        .unwrap();
    assert_eq!(anchor.raw_source_slice, "gone");
    assert_eq!(anchor.side, DiffSide::Base);
    assert!(matches!(
        deleted
            .build_anchor(
                state.session.source.clone(),
                state.session.comparison.clone(),
                0,
                0..4
            )
            .unwrap_err(),
        AnchorResolutionError::NonAnchorableDocument {
            reason: NonAnchorableReason::DeletedOnHead
        }
    ));

    state
        .select_file(RepoRelativePath::parse(FIRST).unwrap(), None)
        .unwrap();
    let markdown = state.document.as_ref().unwrap();
    assert_eq!(markdown.render_mode, RenderMode::RenderedMarkdown);
    assert!(markdown.source_diff.is_none());
}

#[test]
fn review_progress_is_atomic_idempotent_and_tied_to_the_exact_comparison() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let original = store.load_session(id).unwrap();
    let mark = |paths: &[&str], status, expected_revision| {
        SessionMarkOperation::execute(
            &store,
            SessionMarkRequest {
                session_id: id.clone(),
                paths: paths.iter().map(|name| path(name)).collect(),
                status,
                expected_revision,
            },
        )
    };
    let initial = original.revision;
    let reviewed = ReviewStatus::Reviewed;
    mark(&[], reviewed, initial).unwrap_err();
    mark(&[FIRST, "not-changed"], reviewed, initial).unwrap_err();
    assert_eq!(store.load_session(id).unwrap(), original);
    let batch = mark(&["deleted", FIRST, "deleted"], reviewed, initial).unwrap();
    assert_eq!(
        (batch.changed_count, batch.reviewed_count, batch.file_count),
        (2, 2, 5)
    );
    let revision = batch.session_revision;
    assert_eq!(revision, initial.next().unwrap());
    mark(&[OTHER], reviewed, initial).unwrap_err();
    let noop = mark(&["deleted"], reviewed, revision).unwrap();
    assert_eq!(noop.changed_count, 0);
    assert_eq!(noop.session_revision, revision);
    let saved = store.load_session(id).unwrap();
    assert_eq!(saved.reviewed_files, [path(FIRST), path("deleted")]);
    let filtered = FilesListOperation::filtered(
        &store,
        FilesListRequest {
            session_id: id.clone(),
        },
        &FileFilter {
            status: Some(reviewed),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(filtered.files.len(), 2);
    assert!(filtered.files.iter().all(|file| file.status == reviewed));
    let pending = mark(&["deleted"], ReviewStatus::Pending, revision).unwrap();
    assert_eq!(pending.reviewed_count, 1);
    let update = |head: GitObjectId, expected_revision| {
        SessionUpdateComparisonOperation::execute(
            &store,
            SessionUpdateComparisonRequest {
                session_id: id.clone(),
                expected_revision,
                base: opened.comparison.base.clone(),
                merge_base: None,
                head,
            },
        )
        .unwrap()
    };
    let same = update(opened.comparison.head.clone(), pending.session_revision);
    assert_eq!(same.reviewed_files, [path(FIRST)]);
    let changed = update(opened.comparison.base.clone(), same.session_revision);
    assert_eq!(changed.reviewed_files, []);
}

#[test]
fn pending_navigation_continues_from_a_newly_reviewed_path() {
    let (_root, store, opened) = fixture();
    let mut reader = ReviewWindowState::load(store, opened.session_id, opened.view_id).unwrap();
    reader
        .apply_action(ReviewAction::Filter(FileFilter {
            status: Some(ReviewStatus::Pending),
            ..Default::default()
        }))
        .unwrap();
    let middle = reader.files[2].path.clone();
    let next = reader.files[3].path.clone();
    reader.select_file(middle.clone(), None).unwrap();
    reader
        .apply_action(ReviewAction::Mark {
            paths: vec![middle.clone()],
            status: ReviewStatus::Reviewed,
            expected_session_revision: reader.session.session_revision,
        })
        .unwrap();
    assert_eq!(reader.view.selected_file, Some(middle));
    reader.step_changed_file(true);
    assert_eq!(reader.view.selected_file, Some(next));
    reader.step_changed_file(false);
    assert_eq!(
        reader.view.selected_file,
        Some(reader.files[1].path.clone())
    );
}

#[test]
fn tree_expansion_is_checked_and_tabs_reveal_saved_ancestors() {
    let (_root, store, opened) = fixture();
    let id = &opened.session_id;
    let view = &opened.view_id;
    let report = |all, limit| {
        FilesTreeOperation::execute(
            &store,
            FilesTreeRequest {
                session_id: id.clone(),
                view_id: view.clone(),
                filter: FileFilter::default(),
                all,
                offset: 0,
                limit,
            },
        )
    };
    let change = |current: &ViewShowReport, action| {
        ViewExplorerOperation::execute(
            &store,
            &ViewExplorerRequest {
                session_id: id.clone(),
                view_id: view.clone(),
                expected_revision: current.view_revision,
                action,
            },
        )
    };
    let initial = show(&store, id, view);
    assert_eq!(initial.explorer_layout, ExplorerLayout::List);
    let folded = change(&initial, ExplorerAction::CollapseAll).unwrap();
    assert_eq!(folded.expanded_dirs, []);
    assert_eq!(folded.explorer_layout, ExplorerLayout::Tree);
    assert_eq!(folded.selected_file, initial.selected_file);
    let _ = change(&initial, ExplorerAction::ExpandAll).unwrap_err();
    let _ = change(&folded, ExplorerAction::Expand(path("missing"))).unwrap_err();
    let _ = change(&folded, ExplorerAction::Expand(path(FIRST))).unwrap_err();
    let page = report(false, 2).unwrap();
    assert_eq!(
        (page.visible_rows, page.file_count, page.rows.len()),
        (5, 5, 2)
    );
    assert_eq!(page.rows[1].label, "b/deep");
    let all = report(true, 100).unwrap();
    assert_eq!(all.visible_rows, 7);
    assert_eq!(all.rows.iter().filter(|r| !r.is_folder()).count(), 5);
    assert_eq!(folded, show(&store, id, view));
    let deep = change(&folded, ExplorerAction::Expand(path("b"))).unwrap();
    assert_eq!(deep.expanded_dirs, [path("b"), path("b/deep")]);
    assert_eq!(report(false, 100).unwrap().visible_rows, 6);
    let selected = select(&store, &deep, OTHER);
    let collapsed = change(&selected, ExplorerAction::Collapse(path("b"))).unwrap();
    assert_eq!(collapsed.expanded_dirs, []);
    let tab = ViewTabOperation::execute(
        &store,
        &ViewTabRequest {
            session_id: id.clone(),
            view_id: view.clone(),
            expected_revision: collapsed.view_revision,
            action: TabAction::Previous,
        },
    )
    .unwrap();
    assert_eq!(tab.expanded_dirs, [path("a")]);
    let revealed = change(&tab, ExplorerAction::ExpandAll).unwrap();
    assert_eq!(
        revealed.expanded_dirs,
        [path("a"), path("b"), path("b/deep")]
    );
    assert_eq!(report(false, 100).unwrap().rows, all.rows);
    let _ = report(false, 0).unwrap_err();
    let _ = report(false, 1001).unwrap_err();
}

#[test]
fn pane_sizes_default_for_old_views_and_update_without_touching_the_session() {
    let (_tmp, store, opened) = fixture();
    let start = show(&store, &opened.session_id, &opened.view_id);
    let defaults = ViewSplitRatios::default();
    let legacy: ViewSplitRatios =
        facet_json::from_str(r#"{"explorer_ratio":0.22,"comments_ratio":0.28}"#).unwrap();
    assert_eq!(legacy, defaults);
    let old_limit: ViewSplitRatios = facet_json::from_str(
        r#"{"explorer_ratio":0.36000001430511475,"comments_ratio":0.49000000953674316}"#,
    )
    .unwrap();
    old_limit.validate().unwrap();
    let json = facet_json::to_string(&defaults).unwrap();
    assert!(json.contains(r#""explorer_ratio":0.22,"#), "{json}");
    assert_eq!(start.split_ratios, defaults);
    let resize = |expected_revision, update| {
        ViewLayoutOperation::execute(
            &store,
            &ViewLayoutRequest {
                session_id: opened.session_id.clone(),
                view_id: opened.view_id.clone(),
                expected_revision,
                update,
            },
        )
    };
    let initial = start.view_revision;
    for update in [
        LayoutUpdate::default(),
        LayoutUpdate {
            reset: true,
            source_percent: Some(60),
            ..LayoutUpdate::default()
        },
        LayoutUpdate {
            explorer_percent: Some(9),
            ..LayoutUpdate::default()
        },
        LayoutUpdate {
            drafts_percent: Some(51),
            ..LayoutUpdate::default()
        },
        LayoutUpdate {
            source_percent: Some(20),
            ..LayoutUpdate::default()
        },
        LayoutUpdate {
            explorer_percent: Some(48),
            drafts_percent: Some(38),
            ..LayoutUpdate::default()
        },
    ] {
        resize(initial, update).unwrap_err();
        assert_eq!(show(&store, &opened.session_id, &opened.view_id), start);
    }
    let sizes = LayoutUpdate {
        explorer_percent: Some(35),
        drafts_percent: Some(50),
        source_percent: Some(25),
        reset: false,
    };
    let wide = resize(initial, sizes).unwrap();
    assert_eq!(wide.view_revision, initial.next().unwrap());
    assert_eq!(wide.session_revision, start.session_revision);
    assert_eq!(
        wide.split_ratios,
        ViewSplitRatios {
            explorer_ratio: 0.35,
            comments_ratio: 0.50,
            source_ratio: 0.25
        }
    );
    let partial = LayoutUpdate {
        source_percent: Some(70),
        ..LayoutUpdate::default()
    };
    resize(initial, partial).unwrap_err();
    let narrowed = resize(wide.view_revision, partial).unwrap();
    assert_eq!(
        narrowed.split_ratios,
        ViewSplitRatios {
            source_ratio: 0.70,
            ..wide.split_ratios
        }
    );
    assert_eq!(narrowed.selected_file, start.selected_file);
    assert_eq!(narrowed.render_mode, start.render_mode);
    let reset = resize(
        narrowed.view_revision,
        LayoutUpdate {
            reset: true,
            ..LayoutUpdate::default()
        },
    )
    .unwrap();
    assert_eq!(reset.split_ratios, defaults);
    assert_eq!(reset.session_revision, start.session_revision);
}
