use super::*;
use teamy_git::domain::DraftId;

fn begin(root: &Path, win: &str, blob: &str) -> String {
    let args = [
        "window",
        "comment",
        "--window",
        win,
        "--if-revision",
        "2",
        "--path",
        "a.md",
        "--blob-id",
        blob,
        "--byte-start",
        "2",
        "--byte-end",
        "7",
        "--body-stdin",
    ];
    let mut wrong = args;
    wrong[7] = "b.md";
    assert!(!run(root, &wrong).status.success());
    let mut old_revision = args;
    old_revision[5] = "1";
    let rejected = run(root, &old_revision);
    assert!(!rejected.status.success());
    let message = String::from_utf8_lossy(&rejected.stderr);
    assert!(
        message.contains("session_revision") && message.contains("window show"),
        "{message}"
    );
    assert!(!message.contains("Local note"));
    let result = run(root, &args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    for bytes in [result.stdout.as_slice(), result.stderr.as_slice()] {
        let output = String::from_utf8_lossy(bytes);
        assert!(!output.contains("Local note") && !output.contains("Title"));
    }
    let state: LiveWindowSnapshot = facet_json::from_slice(&result.stdout).unwrap();
    let editor = state.editor.unwrap();
    assert!(state.drafts_visible && state.dirty_draft_editor);
    assert!(editor.draft_id.is_none());
    assert_eq!(editor.byte_range.start, 2);
    assert_eq!(editor.byte_range.end, 7);
    assert_eq!(editor.path.as_str(), "a.md");
    assert!(!run(root, &args).status.success());
    assert!(
        !run(root, &["window", "launcher", "--window", win])
            .status
            .success()
    );
    let compare = run(root, &["window", "compare", "--window", win]);
    assert!(!compare.status.success());
    assert!(String::from_utf8_lossy(&compare.stderr).contains("Save or discard"));
    editor.revision.to_string()
}

fn resolve(root: &Path, win: &str, edit: &str, action: &str) -> LiveWindowSnapshot {
    json(
        root,
        &[
            "window",
            "editor",
            "--window",
            win,
            "--action",
            action,
            "--if-edit",
            edit,
        ],
    )
}

pub(super) fn fixture(root: &Path) -> (ReviewOpenReport, DraftDetail) {
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::write(repo.join("a.md"), "Old\n").unwrap();
    let base = commit(&repo);
    fs::write(repo.join("a.md"), "# Title\n\nA **passage**.\n").unwrap();
    fs::write(repo.join("b.md"), "# Other\n\nSecond file.\n").unwrap();
    let head = commit(&repo);
    let (opened, original, _) = prepare(root, &repo, &base, &head);
    (opened, original)
}

#[test]
fn removed_markdown_opens_the_source_and_reports_the_correct_side_before_capture() {
    use teamy_git::domain::DiffSide;
    use teamy_git::domain::RenderMode;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (opened, original) = fixture(root);
    let id = opened.session_id.as_str();
    let files: FilesListReport = json(root, &["files", "list", "--session", id]);
    let file = &files.files[0];
    assert!(file.anchorable && file.base_anchorable);
    let blob = file.base_blob_id.as_ref().unwrap().as_str();
    let (gui, win) = launch(root, id);
    let call = |args: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], args, &["--window", &win]].concat())
    };
    let args = [
        "window",
        "comment",
        "--window",
        &win,
        "--side",
        "base",
        "--path",
        "a.md",
        "--blob-id",
        blob,
        "--byte-start",
        "1",
        "--byte-end",
        "3",
        "--if-revision",
        "2",
        "--body-stdin",
    ];
    let mut wrong = args;
    wrong[9] = original.anchor.blob_id.as_str();
    assert!(!run(root, &wrong).status.success());
    let edit: LiveWindowSnapshot = json(root, &args);
    assert_eq!(edit.render_mode, Some(RenderMode::SplitMarkdown));
    let position = edit.source_position.unwrap();
    assert_eq!(position.side, Some(DiffSide::Base));
    assert_eq!(position.base_line, Some(1));
    assert_eq!(position.column, Some(2));
    let editor = edit.editor.unwrap();
    assert_eq!(editor.side, DiffSide::Base);
    let saved = resolve(root, &win, &editor.revision.to_string(), "save");
    let editor = saved.editor.unwrap();
    let draft = editor.draft_id.unwrap();
    let detail: DraftDetail = json(
        root,
        &["draft", "get", "--session", id, "--draft", draft.as_str()],
    );
    assert_eq!(detail.anchor.side, DiffSide::Base);
    assert_eq!(detail.anchor.raw_source_slice, "ld");
    let shot = capture(root, &win, "base.png");
    let next = call(&["jump", "--line", "1"]);
    assert_eq!(next.source_position.unwrap().side, Some(DiffSide::Head));
    assert_ne!(shot.sha256, capture(root, &win, "head.png").sha256);
    let again = call(&["comment", "--draft", draft.as_str(), "--if-revision", "3"]);
    assert_eq!(again.source_position, Some(position));
    assert_eq!(again.editor.unwrap().side, DiffSide::Base);
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn a_guarded_jump_reveals_removed_markdown_without_mutating_a_rejected_view() {
    use teamy_git::domain::DiffSide;
    use teamy_git::domain::RenderMode;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (opened, _) = fixture(root);
    let id = opened.session_id.as_str();
    let (gui, win) = launch(root, id);
    let call = |args: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], args, &["--window", &win]].concat())
    };
    let initial = call(&["show"]);
    let starting = initial.state.review().unwrap().view_revision;
    let revision = starting.to_string();
    let before = capture(root, &win, "rendered.png");
    for options in [
        &["--base-line", "1"][..],
        &["--base-line", "100", "--if-revision", &revision],
        &[
            "--base-line",
            "1",
            "--column",
            "99",
            "--if-revision",
            &revision,
        ],
        &["--base-line", "1", "--if-revision", "999"],
    ] {
        let result = run(
            root,
            &[&["window", "jump", "--window", &win][..], options].concat(),
        );
        assert!(!result.status.success());
        let rejected = call(&["reload"]);
        assert_eq!(rejected.state, initial.state);
        assert_eq!(rejected.render_mode, Some(RenderMode::RenderedMarkdown));
        assert_eq!(rejected.back_count, 0);
    }
    let moved = call(&[
        "jump",
        "--base-line",
        "1",
        "--column",
        "2",
        "--if-revision",
        &revision,
    ]);
    let next = moved.state.review().unwrap().view_revision;
    assert_eq!(next, starting.next().unwrap());
    assert_eq!(moved.back_count, 1);
    assert_eq!(moved.render_mode, Some(RenderMode::SplitMarkdown));
    let pos = moved.source_position.unwrap();
    assert_eq!(pos.side, Some(DiffSide::Base));
    assert_eq!(pos.base_line, Some(1));
    assert_eq!(pos.column, Some(2));
    assert_ne!(capture(root, &win, "source.png").sha256, before.sha256);
    let back = call(&[
        "navigate",
        "--direction",
        "back",
        "--if-revision",
        &next.to_string(),
    ]);
    assert_eq!(back.render_mode, initial.render_mode);
    assert_eq!(back.source_position, initial.source_position);
    assert_eq!(back.forward_count, 1);
    call(&["close"]);
    await_exit(gui, root, &win);
}

#[test]
fn edits_are_private_guarded_and_conflicts_keep_the_text() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (opened, original) = fixture(root);
    let id = opened.session_id.as_str();
    let (gui, win) = launch(root, id);
    let edit = begin(root, &win, original.anchor.blob_id.as_str());
    let saved = resolve(root, &win, &edit, "save");
    assert!(!saved.dirty_draft_editor);
    let editor = saved.editor.unwrap();
    let draft = editor.draft_id.unwrap();
    assert_ne!(draft, original.draft_id);
    let detail: DraftDetail = json(
        root,
        &["draft", "get", "--session", id, "--draft", draft.as_str()],
    );
    assert_eq!(detail.body, "Local note");
    assert_eq!(detail.anchor.raw_source_slice, "Title");
    assert_eq!(detail.session_revision.value(), 3);
    assert!(
        !run(
            root,
            &[
                "window",
                "editor",
                "--window",
                &win,
                "--action",
                "discard",
                "--if-edit",
                &edit
            ]
        )
        .status
        .success()
    );

    external_conflict(root, &win, id, &edit, &draft);
    close_window(gui, root, &win);
}

fn external_conflict(root: &Path, win: &str, id: &str, edit: &str, draft: &DraftId) {
    let editing: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "comment",
            "--window",
            win,
            "--draft",
            draft.as_str(),
            "--if-revision",
            "3",
            "--body-stdin",
        ],
    );
    let current = editing.editor.unwrap().revision.to_string();
    assert_ne!(edit, current);
    fs::write(root.join("new.txt"), "A newer version").unwrap();
    let updated = run(
        root,
        &[
            "draft",
            "update",
            "--session",
            id,
            "--draft",
            draft.as_str(),
            "--if-revision",
            "3",
            "--body-file",
            "new.txt",
        ],
    );
    assert!(updated.status.success());
    let save = run(
        root,
        &[
            "window",
            "editor",
            "--window",
            win,
            "--action",
            "save",
            "--if-edit",
            &current,
        ],
    );
    assert!(!save.status.success());
    let conflict: LiveWindowSnapshot = json(root, &["window", "show", "--window", win]);
    assert!(conflict.dirty_draft_editor && conflict.editor.unwrap().conflict);
    let latest = resolve(root, win, &current, "reload");
    assert!(!latest.dirty_draft_editor);
    let clean = latest.editor.unwrap();
    assert!(!clean.conflict);
    assert_eq!(clean.draft_id, Some(draft.clone()));
    let detail: DraftDetail = json(
        root,
        &["draft", "get", "--session", id, "--draft", draft.as_str()],
    );
    assert_eq!(detail.body, "A newer version");
    assert!(
        resolve(root, win, &clean.revision.to_string(), "discard")
            .editor
            .is_none()
    );
}

fn close_decision(root: &Path, win: &str, decision: &str, edit: &str) -> LiveWindowSnapshot {
    json(
        root,
        &[
            "window",
            "close",
            "--window",
            win,
            "--decision",
            decision,
            "--if-edit",
            edit,
        ],
    )
}

#[cfg(windows)]
#[test]
#[ignore = "opens a visible desktop window and sends a native close request"]
fn native_close_preserves_edits_and_waits_for_a_decision() {
    check_close_save(true);
}

#[test]
fn headless_close_preserves_edits_and_waits_for_a_decision() {
    check_close_save(false);
}

fn check_close_save(native: bool) {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (opened, original) = fixture(root);
    let id = opened.session_id.as_str();
    let (gui, win) = if native {
        registered(
            root,
            Desktop(
                cli(root)
                    .args(["review", "gui", "--session", id])
                    .spawn()
                    .unwrap(),
            ),
        )
    } else {
        launch(root, id)
    };
    let edit = begin(root, &win, original.anchor.blob_id.as_str());
    if native {
        #[cfg(windows)]
        request_native_close(&gui);
    } else {
        let _: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    }
    let timer = Instant::now();
    loop {
        let snapshot: LiveWindowSnapshot = json(root, &["window", "show", "--window", &win]);
        assert!(snapshot.dirty_draft_editor);
        if snapshot.editor.unwrap().confirming_close {
            break;
        }
        assert!(timer.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(75));
    }
    capture(root, &win, "confirm.png");
    assert!(
        !run(
            root,
            &[
                "window",
                "close",
                "--window",
                &win,
                "--decision",
                "discard",
                "--if-edit",
                "0"
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(root, &["window", "launcher", "--window", &win])
            .status
            .success()
    );
    let keep = close_decision(root, &win, "cancel", &edit);
    assert!(keep.dirty_draft_editor && !keep.editor.unwrap().confirming_close);
    let check: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    assert!(check.editor.unwrap().confirming_close);
    let saved = close_decision(root, &win, "save", &edit);
    assert!(!saved.dirty_draft_editor);
    let created = saved.editor.unwrap().draft_id.unwrap();
    await_exit(gui, root, &win);
    let detail: DraftDetail = json(
        root,
        &["draft", "get", "--session", id, "--draft", created.as_str()],
    );
    assert_eq!(detail.body, "Local note");
    assert!(
        !run(root, &["window", "show", "--window", &win])
            .status
            .success()
    );
}

#[test]
fn closing_with_discard_leaves_the_saved_session_unchanged() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (opened, original) = fixture(root);
    let id = opened.session_id.as_str();
    let (gui, win) = launch(root, id);
    let edit = begin(root, &win, original.anchor.blob_id.as_str());
    let check: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    assert!(check.editor.unwrap().confirming_close);
    let exited = close_decision(root, &win, "discard", &edit);
    assert!(!exited.dirty_draft_editor && exited.editor.is_none());
    await_exit(gui, root, &win);
    let report: SessionShowReport = json(root, &["session", "show", "--session", id]);
    assert_eq!(report.session_revision, original.session_revision);
    assert_eq!(report.drafts.len(), 1);
}

#[test]
fn close_launcher_replies_before_unregistering() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (gui, win) = registered(root, empty_window(root));
    let closed: LiveWindowSnapshot = json(root, &["window", "close", "--window", &win]);
    assert!(matches!(closed.state, WindowState::Launcher { .. }));
    await_exit(gui, root, &win);
    let list: WindowListReport = json(root, &["window", "list"]);
    assert_eq!(list.windows, []);
}

#[test]
fn export_shows_only_counts_in_rpc_and_invalidates_when_drafts_change() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (opened, original) = fixture(root);
    let id = opened.session_id.as_str();
    let (gui, win) = launch(root, id);
    let call = |args: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], args, &["--window", &win]].concat())
    };
    let export = |args: &[&str]| {
        run(
            root,
            &[&["window", "export", "--window", &win][..], args].concat(),
        )
    };

    assert!(!export(&["--if-revision", "1"]).status.success());
    assert!(!export(&["--copy"]).status.success());
    assert!(!export(&["--copy", "--if-revision", "2"]).status.success());
    assert!(!export(&["--dismiss", "--include-stale"]).status.success());
    let before = call(&["show"]);
    let first = call(&["export", "--if-revision", "2"]);
    let preview = first.export.unwrap();
    assert_eq!(preview.exported_count, 1);
    assert_eq!(preview.draft_count, 1);
    assert_eq!(preview.stale_count, 0);
    assert_eq!(preview.session_revision.value(), 2);
    assert!(!preview.include_quotes && !preview.include_stale && !preview.copy_requested);
    assert_eq!(before.state, first.state);
    let clipboard = export(&["--copy", "--if-revision", "2"]);
    assert!(!clipboard.status.success());
    assert!(
        String::from_utf8_lossy(&clipboard.stderr)
            .contains("clipboard is unavailable in headless mode")
    );
    assert!(!call(&["show"]).export.unwrap().copy_requested);
    let no_quotes = capture(root, &win, "review.png");
    let quoted = export(&["--include-quotes"]);
    assert!(quoted.status.success());
    for output in [
        quoted,
        run(root, &["window", "show", "--window", &win]),
        run(root, &["window", "list"]),
    ] {
        for bytes in [output.stdout, output.stderr] {
            let text = String::from_utf8(bytes).unwrap();
            assert!(!text.contains("Title") && !text.contains("Local note"));
        }
    }
    assert!(call(&["show"]).export.unwrap().include_quotes);
    assert_ne!(no_quotes.sha256, capture(root, &win, "quoted.png").sha256);
    assert!(!export(&["--copy", "--if-revision", "2"]).status.success());
    assert!(call(&["export", "--dismiss"]).export.is_none());

    let dirty = begin(root, &win, original.anchor.blob_id.as_str());
    let blocked = export(&[]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("Save or discard"));
    resolve(root, &win, &dirty, "discard");
    assert!(call(&["export"]).export.is_some());

    fs::write(root.join("updated.txt"), "A newer version").unwrap();
    let updated = run(
        root,
        &[
            "draft",
            "update",
            "--session",
            id,
            "--draft",
            original.draft_id.as_str(),
            "--if-revision",
            "2",
            "--body-file",
            "updated.txt",
        ],
    );
    assert!(updated.status.success());
    assert!(!export(&["--copy", "--if-revision", "2"]).status.success());
    let refreshed = call(&["reload"]);
    assert!(refreshed.export.is_none());
    let current = call(&["export", "--if-revision", "3"]).export.unwrap();
    assert_eq!(current.session_revision.value(), 3);
    call(&["close"]);
    await_exit(gui, root, &win);
}
