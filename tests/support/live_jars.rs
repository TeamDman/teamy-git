use super::*;
use teamy_git::domain::ClassSelection;
use teamy_git::domain::ClassView;
use teamy_git::domain::JarKind;
use teamy_git_jar::fixtures::review_jar;

fn write_jars(root: &Path) {
    for (name, head) in [("base.jar", false), ("head.jar", true)] {
        fs::write(root.join(name), review_jar(head).unwrap()).unwrap();
    }
}

#[test]
fn class_selection_is_live_and_preserves_raw_bytes_and_method_identity() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write_jars(root);
    let _: ReviewOpenReport = json(
        root,
        &[
            "review",
            "jars",
            "--base",
            "base.jar",
            "--head",
            "head.jar",
            "--session",
            "sample",
        ],
    );
    let (gui, win) = launch(root, "sample");
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let initial = call(&["show"]);
    assert_eq!(initial.jar.unwrap().kind, JarKind::Bytecode);
    assert_eq!(initial.jar_counts.unwrap().total(), 3);
    let listing = capture(root, &win, "listing.png");
    check_method_selection(root, &win, call);
    let raw = call(&["class", "--class-view", "raw", "--if-revision", "1"]);
    assert_eq!(raw.class_selection.as_ref().unwrap().view, ClassView::Raw);
    assert_ne!(capture(root, &win, "raw.png").sha256, listing.sha256);
    let split = call(&[
        "diff",
        "set",
        "--layout",
        "split",
        "--eol",
        "ignore-crlf",
        "--if-revision",
        "1",
    ]);
    assert_eq!(split.class_selection, raw.class_selection);
    let resource = call(&[
        "select-file",
        "--path",
        "assets/config.json",
        "--if-revision",
        "2",
    ]);
    assert!(resource.class_selection.is_none());
    assert!(
        !run(
            root,
            &["window", "class", "--window", &win, "--if-revision", "3"]
        )
        .status
        .success()
    );
    let back = call(&["navigate", "--direction", "back", "--if-revision", "3"]);
    assert_eq!(back.class_selection, raw.class_selection);
    let reset = call(&["class", "--if-revision", "4"]);
    assert_eq!(reset.class_selection, Some(ClassSelection::default()));
    let lines = call(&[
        "select-file",
        "--path",
        "demo/Shifted.class",
        "--if-revision",
        "4",
    ]);
    assert_eq!(lines.jar.unwrap().kind, JarKind::LineNumbersOnly);
    let changed = call(&[
        "class",
        "--method",
        "convert",
        "--descriptor",
        "(I)I",
        "--if-revision",
        "5",
    ]);
    assert_eq!(
        changed.class_selection.unwrap().method.unwrap().name,
        "convert"
    );
    close_window(gui, root, &win);
}

#[test]
fn opening_a_listing_hit_restores_bytecode_then_back_returns_to_raw_bytes() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (gui, win) = attach_sample(root, empty_window(root));
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let raw = call(&["class", "--class-view", "raw", "--if-revision", "1"]);
    let search = call(&[
        "search",
        "--text",
        "iconst_2",
        "--changes-only",
        "--side",
        "head",
    ]);
    let picker = search.search_picker.unwrap();
    assert_eq!(picker.files_searched, 3);
    assert_eq!(picker.match_count, Some(1));
    assert_eq!(picker.listing, Some(JarKind::Bytecode));
    assert_eq!(picker.truncated_listings, 0);
    let invalid = run(
        root,
        &[
            "window",
            "search",
            "--window",
            &win,
            "--pick",
            "1",
            "--if-revision",
            "9",
        ],
    );
    assert!(!invalid.status.success());
    assert_eq!(call(&["show"]).class_selection, raw.class_selection);
    let selected = call(&["search", "--pick", "1", "--if-revision", "1"]);
    assert_eq!(selected.class_selection, Some(ClassSelection::default()));
    assert_eq!(selected.find.unwrap().match_count, 1);
    assert_eq!(
        selected.source_position.unwrap().head_line,
        picker.head_line
    );
    let revision = selected
        .state
        .review()
        .unwrap()
        .view_revision
        .value()
        .to_string();
    let back = call(&[
        "navigate",
        "--direction",
        "back",
        "--if-revision",
        &revision,
    ]);
    assert_eq!(back.class_selection, raw.class_selection);
    let revision = back
        .state
        .review()
        .unwrap()
        .view_revision
        .value()
        .to_string();
    let shifted = call(&[
        "select-file",
        "--path",
        "demo/Shifted.class",
        "--if-revision",
        &revision,
    ]);
    let revision = shifted
        .state
        .review()
        .unwrap()
        .view_revision
        .value()
        .to_string();
    let results = call(&["search", "--text", "iconst_1", "--side", "base"]);
    assert_eq!(results.search_picker.unwrap().match_count, Some(1));
    let resumed = call(&["search", "--pick", "1", "--if-revision", &revision]);
    assert_eq!(resumed.class_selection, Some(ClassSelection::default()));
    assert!(resumed.source_position.unwrap().base_line.is_some());
    assert_eq!(resumed.find.unwrap().match_count, 1);
    close_window(gui, root, &win);
}

fn attach_sample(root: &Path, gui: Desktop) -> (Desktop, String) {
    write_jars(root);
    let (gui, win) = registered(root, gui);
    let _: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "launcher",
            "--window",
            &win,
            "--mode",
            "jars",
            "--base",
            "base.jar",
            "--head",
            "head.jar",
            "--session",
            "sample",
        ],
    );
    let opened: LiveWindowSnapshot = json(root, &["window", "submit", "--window", &win]);
    assert_eq!(opened.class_selection, Some(ClassSelection::default()));
    assert!(opened.java_source.is_none());
    (gui, win)
}

#[test]
fn missing_provider_and_bad_requests_leave_the_current_class_intact() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let gui = Desktop(
        cli(root)
            .env_remove("TEAMY_GIT_VINEFLOWER")
            .args(["gui", "--headless"])
            .spawn()
            .unwrap(),
    );
    let (gui, win) = attach_sample(root, gui);
    for (args, message) in [
        (
            &["--class-view", "source", "--if-revision", "1"][..],
            "TEAMY_GIT_VINEFLOWER",
        ),
        (&["--class-view", "source"], "--if-revision"),
        (&["--cancel", "--if-revision", "1"], "Use --cancel"),
        (&["--cancel", "--class-view", "source"], "Use --cancel"),
        (&["--cancel"], "No Java source request"),
    ] {
        let result = run(
            root,
            &[&["window", "class", "--window", &win][..], args].concat(),
        );
        assert!(!result.status.success());
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains(message), "{args:?} {error}");
        let state: LiveWindowSnapshot = json(root, &["window", "show", "--window", &win]);
        assert_eq!(state.class_selection, Some(ClassSelection::default()));
        assert_eq!(state.jar.unwrap().kind, JarKind::Bytecode);
        assert!(state.java_source.is_none() && state.pending_operation.is_none());
    }
    close_window(gui, root, &win);
}

#[test]
#[ignore = "requires explicitly configured local Vineflower 1.12.0 and Java 17+"]
fn live_java_matches_cli_and_preserves_evidence() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (gui, win) = attach_sample(root, empty_window(root));
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let focused = [
        "--class-view",
        "source",
        "--method",
        "value",
        "--descriptor",
        "(I)I",
    ];
    let listing = capture(root, &win, "listing.png");
    let java = call(&[&["class"][..], &focused, &["--if-revision", "1"]].concat());
    let diff: FilesDiffReport = json(
        root,
        &[
            &[
                "files",
                "diff",
                "--session",
                "sample",
                "--path",
                "demo/Counter.class",
            ][..],
            &focused,
        ]
        .concat(),
    );
    let class = diff.class.unwrap();
    assert_eq!(java.jar, diff.jar);
    assert_eq!(java.class_selection.as_ref(), Some(&class.selection));
    assert_eq!(java.java_source, class.source);
    let source = java.java_source.as_ref().unwrap();
    assert!(source.method_focused && !source.identical_text && source.fallback.is_none());
    assert_eq!(source.mapped_methods, 1);
    let shot = capture(root, &win, "java.png");
    assert_ne!(listing.sha256, shot.sha256);
    let invalid = run(
        root,
        &[
            "window",
            "class",
            "--window",
            &win,
            "--class-view",
            "source",
            "--method",
            "value",
            "--descriptor",
            "()I",
            "--if-revision",
            "1",
        ],
    );
    assert!(!invalid.status.success());
    assert_eq!(call(&["show"]).class_selection, java.class_selection);
    let outline = call(&["methods", "--query", "value (I)I"])
        .method_picker
        .unwrap();
    assert_eq!(outline.target_view, ClassView::Source);
    let selected = call(&["methods", "--pick", "1", "--if-revision", "1"]);
    assert_eq!(selected.java_source, java.java_source);
    let raw = call(&["class", "--class-view", "raw", "--if-revision", "1"]);
    assert!(raw.java_source.is_none());
    assert_eq!(java.jar, raw.jar);
    let all = call(&["class", "--class-view", "source", "--if-revision", "1"]);
    let cached = all.java_source.unwrap();
    assert_eq!(cached.provenance, source.provenance);
    assert!(!cached.method_focused);
    let find = call(&["find", "--text", "return var0 + 2"]);
    assert_eq!(find.find.unwrap().match_count, 1);
    let bytecode = call(&["class", "--if-revision", "1"]);
    assert!(bytecode.java_source.is_none() && bytecode.find.is_none());
    assert_eq!(bytecode.jar, java.jar);
    assert_eq!(bytecode.class_selection, Some(ClassSelection::default()));
    let shifted = call(&[
        "select-file",
        "--path",
        "demo/Shifted.class",
        "--if-revision",
        "1",
    ]);
    assert_eq!(shifted.jar.unwrap().kind, JarKind::LineNumbersOnly);
    let matching = call(&["class", "--class-view", "source", "--if-revision", "2"]);
    assert!(matching.java_source.unwrap().identical_text);
    assert_eq!(matching.hidden_context_lines, Some(0));
    assert!(matching.displayed_source_rows.unwrap() > 3);
    close_window(gui, root, &win);
}

fn check_method_selection(root: &Path, win: &str, call: impl Fn(&[&str]) -> LiveWindowSnapshot) {
    let method = call(&[
        "class",
        "--method",
        "value",
        "--descriptor",
        "(I)I",
        "--if-revision",
        "1",
    ]);
    let key = method.class_selection.unwrap().method.unwrap();
    assert_eq!(key.name, "value");
    assert_eq!(key.descriptor, "(I)I");
    for args in [
        &[
            "--method",
            "value",
            "--descriptor",
            "()I",
            "--if-revision",
            "1",
        ][..],
        &["--method", "value", "--if-revision", "1"],
        &["--class-view", "raw", "--if-revision", "2"],
    ] {
        let out = run(
            root,
            &[&["window", "class", "--window", win][..], args].concat(),
        );
        assert!(!out.status.success());
        assert_eq!(
            call(&["show"]).class_selection.unwrap().method.as_ref(),
            Some(&key)
        );
    }
}

#[test]
fn jar_picker_and_swap_open_the_same_review_without_an_extra_window() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write_jars(root);
    let (gui, win) = registered(root, empty_window(root));
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let initial = call(&["show"]);
    let form = call(&[
        "launcher", "--mode", "jars", "--base", "head.jar", "--picker", "head-jar", "--query",
        "BASE",
    ]);
    assert_eq!(form.launcher_mode, Some(LauncherMode::Jars));
    assert_eq!(form.launcher_picker, Some(LauncherPicker::HeadJar));
    assert_eq!(form.matching_jars, Some(1));
    let picking = capture(root, &win, "picker.png");
    let invalid = run(
        root,
        &[
            "window",
            "launcher",
            "--window",
            &win,
            "--picker",
            "head-folder",
        ],
    );
    assert!(!invalid.status.success());
    let filled = call(&[
        "launcher",
        "--head",
        "base.jar",
        "--swap",
        "--session",
        "sample",
    ]);
    assert!(filled.launcher_picker.is_none());
    assert_ne!(capture(root, &win, "filled.png").sha256, picking.sha256);
    let review = call(&["submit"]);
    assert_eq!(review.window_id, initial.window_id);
    assert_eq!(review.pid, initial.pid);
    assert_eq!(review.matching_files, 3);
    assert_eq!(review.selected_file.unwrap().as_str(), "demo/Counter.class");
    let list: FilesListReport = json(root, &["files", "list", "--session", "sample"]);
    assert_eq!(review.jar, list.files[1].jar);
    assert_eq!(review.jar_counts, list.jar_counts);
    assert_eq!(
        json::<WindowListReport>(root, &["window", "list"])
            .windows
            .len(),
        1
    );
    let diff: FilesDiffReport = json(
        root,
        &[
            "files",
            "diff",
            "--session",
            "sample",
            "--path",
            "demo/Counter.class",
        ],
    );
    assert!(
        diff.lines
            .iter()
            .any(|line| line.head_line.is_some() && line.text.contains("iconst_2"))
    );
    close_window(gui, root, &win);
}

#[test]
fn methods_filter_keeps_original_numbers_and_guards_the_current_listing() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let (gui, win) = attach_sample(root, empty_window(root));
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let reject = |args: &[&str]| {
        let result = run(
            root,
            &[&["window", "methods", "--window", &win][..], args].concat(),
        );
        assert!(!result.status.success(), "{args:?}");
    };
    reject(&["--pick", "1", "--if-revision", "1"]);
    let actions = call(&["commands", "--query", "class-view"])
        .command_palette
        .unwrap();
    assert_eq!(actions.commands.len(), 3);
    let shortcut = call(&["commands", "--query", "Ctrl+Shift+O"])
        .command_palette
        .unwrap();
    assert_eq!(shortcut.commands[0].cli, "window methods");
    assert!(shortcut.commands[0].unavailable.is_none());
    call(&[
        "select-file",
        "--path",
        "demo/Shifted.class",
        "--if-revision",
        "1",
    ]);
    let raw = call(&["class", "--class-view", "raw", "--if-revision", "2"]);
    let all = call(&["methods"]).method_picker.unwrap();
    assert_eq!(all.target_view, ClassView::Bytecode);
    assert_eq!((all.total_count, all.visible_count), (2, 2));
    assert_eq!(all.selected.unwrap().name, "<init>");
    let filtered = call(&["methods", "--query", "CONVERT (i)i line"])
        .method_picker
        .unwrap();
    assert_eq!(filtered.visible_count, 1);
    assert_eq!(filtered.selected_number, Some(2));
    assert_eq!(filtered.selected.as_ref().unwrap().descriptor, "(I)I");
    for bad in [
        &["--pick", "0", "--if-revision", "2"][..],
        &["--pick", "1", "--if-revision", "2"],
        &["--pick", "3", "--if-revision", "2"],
        &["--pick", "2", "--if-revision", "1"],
        &["--pick", "2", "--all", "--if-revision", "2"],
        &["--pick", "2"],
        &["--all"],
        &["--dismiss", "--query", "convert"],
        &["--query", &"x".repeat(257)],
    ] {
        reject(bad);
    }
    let before = call(&["show"]);
    assert_eq!(before.class_selection, raw.class_selection);
    assert_eq!(before.method_picker.as_ref(), Some(&filtered));
    let method = call(&["methods", "--pick", "2", "--if-revision", "2"]);
    assert!(method.method_picker.is_none());
    let listing = method.class_selection.unwrap();
    assert_eq!(listing.view, ClassView::Bytecode);
    assert_eq!(listing.method.unwrap().name, "convert");
    assert_eq!(
        call(&["methods"]).method_picker.unwrap().selected_number,
        Some(2)
    );
    let none = call(&["methods", "--query", "absent"])
        .method_picker
        .unwrap();
    assert!(none.selected.is_none() && none.selected_number.is_none());
    assert_eq!(none.visible_count, 0);
    let reset = call(&["methods", "--all", "--if-revision", "2"]);
    assert_eq!(reset.class_selection, Some(ClassSelection::default()));
    assert!(reset.method_picker.is_none());
    call(&["methods"]);
    assert!(call(&["methods", "--dismiss"]).method_picker.is_none());
    call(&["methods"]);
    let config = call(&[
        "select-file",
        "--path",
        "assets/config.json",
        "--if-revision",
        "2",
    ]);
    assert!(config.method_picker.is_none());
    reject(&[]);
    close_window(gui, root, &win);
}

#[test]
fn version_picker_holds_its_targets_across_rebuilds_and_matches_cli_pins() {
    use teamy_git::operations::ReviewBatchReport;
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let version = |target: &str| {
        let libs = root.join(target).join("build/libs");
        fs::create_dir_all(&libs).unwrap();
        write_jars(&libs);
    };
    version("mc-1");
    version("mc-2");
    let (gui, win) = registered(root, empty_window(root));
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let preview = call(&[
        "launcher",
        "--mode",
        "jars",
        "--base",
        "mc-1/build/libs/base.jar",
        "--head",
        "mc-1/build/libs/head.jar",
        "--picker",
        "pairs",
        "--query",
        "mc-2",
    ]);
    assert_eq!(preview.matching_folder_pairs, Some(1));
    assert_eq!(preview.folder_batch, Vec::<String>::new());
    let picker = capture(root, &win, "choices.png");
    version("mc-3");
    // Matching was explicit. A new target may not join an already previewed set.
    let selected = call(&["launcher", "--all-jars"]);
    assert_eq!(selected.folder_batch, ["mc-1", "mc-2"]);
    assert_ne!(picker.sha256, capture(root, &win, "batch.png").sha256);
    reject_incompatible_jar_choices(root, &win, &selected.folder_batch, call);
    let results = call(&["submit"]);
    assert_eq!(
        results.state,
        WindowState::Launcher {
            saved_session_count: 2
        }
    );
    let compare = results.compare_picker.unwrap();
    assert_eq!(compare.sessions.len(), 2);
    assert_eq!(compare.total_paths, Some(3));
    assert_eq!(compare.reviewed_changes, 0);
    let cli: ReviewBatchReport = json(
        root,
        &[
            "review",
            "batch",
            "--base",
            "*/build/libs/base.jar",
            "--head",
            "*/build/libs/head.jar",
            "--jars",
            "--pair",
            "mc-1",
            "--pair",
            "mc-2",
        ],
    );
    assert!(cli.reviews.iter().all(|r| r.reused));
    assert_eq!(cli.session_ids(), compare.sessions);
    let selected = call(&["compare", "--path", "demo/Counter.class"])
        .compare_picker
        .unwrap();
    let target = &selected.targets[0];
    let opened = call(&[
        "compare",
        "--open",
        target.session_id.as_str(),
        "--path",
        "demo/Counter.class",
        "--if-revision",
        &target.view_revision.value().to_string(),
    ]);
    assert_eq!(opened.window_id, preview.window_id);
    assert_eq!(opened.jar.unwrap().kind, JarKind::Bytecode);
    let single = call(&[
        "launcher",
        "--base",
        "*/build/libs/base.jar",
        "--head",
        "*/build/libs/head.jar",
        "--pair",
        "mc-3",
        "--session",
        "single",
    ]);
    assert_eq!(single.folder_pair.as_deref(), Some("mc-3"));
    assert_eq!(single.folder_batch, Vec::<String>::new());
    assert_eq!(call(&["submit"]).jar_counts.unwrap().total(), 3);
    let changed = call(&["launcher", "--base", "mc-2/build/libs/base.jar"]);
    assert!(changed.folder_pair.is_none() && changed.folder_batch.is_empty());
    close_window(gui, root, &win);
}

fn reject_incompatible_jar_choices(
    root: &Path,
    win: &str,
    expected: &[String],
    call: impl Fn(&[&str]) -> LiveWindowSnapshot,
) {
    for args in [
        &["--pair", "../invalid"][..],
        &["--all-sources"],
        &["--all-jars", "--pair", "mc-1"],
        &["--pair", "mc-1", "--pair", "mc-1"],
        &["--all-jars", "--session", "ambiguous"],
    ] {
        assert!(
            !run(
                root,
                &[&["window", "launcher", "--window", win][..], args].concat()
            )
            .status
            .success()
        );
    }
    assert_eq!(call(&["show"]).folder_batch, expected);
    assert_eq!(
        call(&["launcher", "--mode", "folders"]).folder_batch,
        Vec::<String>::new()
    );
    assert_eq!(call(&["launcher", "--mode", "jars"]).folder_batch, expected);
}

#[test]
fn class_versions_share_evidence_with_cli_and_keep_method_picker_local() {
    use teamy_git::domain::DiffSide;
    use teamy_git::operations::FilesVariantsReport;
    use teamy_git_jar::fixtures::variant_jar;
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write_jars(root);
    fs::write(root.join("third.jar"), variant_jar().unwrap()).unwrap();
    for (id, file) in [("left", "head.jar"), ("right", "third.jar")] {
        let _: ReviewOpenReport = json(
            root,
            &[
                "review",
                "jars",
                "--session",
                id,
                "--base",
                "base.jar",
                "--head",
                file,
            ],
        );
    }
    let (gui, win) = registered(root, empty_window(root));
    let path = "demo/Counter.class";
    let pinned = ["--left", "left", "--right", "right", "--path", path];
    let cli: FilesVariantsReport = json(root, &[&["files", "variants"][..], &pinned].concat());
    let compare: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "compare",
            "--window",
            &win,
            "--session",
            "left",
            "--session",
            "right",
            "--path",
            path,
        ],
    );
    let cmd = ["window", "variants", "--window", &win];
    let call = |extra: &[&str]| {
        let state: LiveWindowSnapshot = json(root, &[&cmd[..], extra].concat());
        assert_eq!(state.state, compare.state);
        assert_eq!(state.window_id.as_str(), win);
        state.compare_picker.unwrap()
    };
    let diff = |flags: &[&str]| call(flags).variant_diff.unwrap();
    let first = diff(&pinned);
    assert_eq!(first.summary, cli.summary);
    assert_eq!(first.class_selection, Some(ClassSelection::default()));
    assert!(!first.class_truncated);
    let listing = capture(root, &win, "versions.png");
    let picker = diff(&["--methods", "--query", "(I)I"]);
    let matched = picker.method_picker.unwrap();
    assert_eq!(matched.visible_count, 1);
    assert_eq!(matched.selected.unwrap().name, "value");
    assert_ne!(listing.sha256, capture(root, &win, "overloads.png").sha256);
    assert_eq!(
        diff(&["--query", "()I"])
            .method_picker
            .unwrap()
            .visible_count,
        0
    );
    assert!(diff(&["--dismiss"]).method_picker.is_none());
    let focused = diff(&["--method", "value", "--descriptor", "(I)I"]);
    let selected = focused.class_selection.unwrap();
    assert_eq!(selected.method.as_ref().unwrap().name, "value");
    let swapped = diff(&["--swap"]);
    assert_eq!(swapped.summary.left.session_id.as_str(), "right");
    assert_eq!(swapped.class_selection.as_ref(), Some(&selected));
    assert_eq!(
        diff(&["--eol", "ignore-crlf"]).class_selection,
        Some(selected)
    );
    let raw = diff(&["--class-view", "raw"]);
    assert_eq!(raw.class_selection.unwrap().view, ClassView::Raw);
    assert_ne!(listing.sha256, capture(root, &win, "block-diff.png").sha256);
    let bases = diff(&["--side", "base"]);
    assert!(bases.same_entry);
    assert_eq!(bases.summary.side, DiffSide::Base);
    assert_eq!(bases.summary.jar.unwrap().kind, JarKind::Unchanged);
    assert_eq!(diff(&["--class-view", "raw"]).summary.side, DiffSide::Base);
    for flags in [
        &["--query", "value"][..],
        &["--method", "value", "--descriptor", "(I)I"],
        &["--class-view", "source"],
        &["--methods", "--class-view", "raw"],
        &["--class-view", "bytecode", "--path", "demo/Shifted.class"],
    ] {
        assert!(!run(root, &[&cmd[..], flags].concat()).status.success());
    }
    assert!(diff(&[]).same_entry);
    let results = call(&["--dismiss"]);
    assert!(results.variant_diff.is_none());
    assert_eq!(results.reviewed_changes, 0);
    close_window(gui, root, &win);
}

#[test]
fn selected_symbol_lands_on_exact_listing_line_for_fixed_and_moved_slots() {
    use teamy_git::operations::FilesDiffReport;
    use teamy_git::operations::FilesVariantsReport;
    use teamy_git_jar::fixtures::jar;
    use teamy_git_jar::fixtures::literal_counter;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let path = "demo/Counter.class";
    for (name, value, moved) in [("a", 42, false), ("b", 43, false), ("c", 44, true)] {
        let archive = jar(&[(path, &literal_counter(value, moved))]).unwrap();
        fs::write(root.join(format!("{name}.jar")), archive).unwrap();
    }
    for (id, head) in [("literal", "b.jar"), ("moved", "c.jar")] {
        let _: ReviewOpenReport = json(
            root,
            &[
                "review",
                "jars",
                "--base",
                "a.jar",
                "--head",
                head,
                "--session",
                id,
            ],
        );
    }
    let method = ["--method", "value", "--descriptor", "()I"];
    let evidence: FilesDiffReport = json(
        root,
        &[
            &["files", "diff", "--session", "literal", "--path", path][..],
            &method,
        ]
        .concat(),
    );
    let line = evidence.class.unwrap().reference_head_line.unwrap();
    assert!(
        evidence
            .lines
            .iter()
            .any(|l| l.head_line == Some(line) && l.text.contains("#16  int 43"))
    );
    let (gui, win) = launch(root, "literal");
    let call = |args: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], args, &["--window", &win]].concat())
    };
    let picked = call(&[&["class", "--if-revision", "1"][..], &method].concat());
    assert_eq!(picked.source_position.unwrap().head_line, Some(line));
    let versions = ["--left", "literal", "--right", "moved", "--path", path];
    let pair: FilesVariantsReport = json(
        root,
        &[&["files", "variants"][..], &versions, &method].concat(),
    );
    let address = pair.class.unwrap().reference_head_line.unwrap();
    assert!(
        pair.lines
            .iter()
            .any(|l| l.head_line == Some(address) && l.text.contains("#17  int 44"))
    );
    call(&[
        "compare",
        "--session",
        "literal",
        "--session",
        "moved",
        "--path",
        path,
    ]);
    let displayed = call(&[&["variants"][..], &versions, &method].concat())
        .compare_picker
        .unwrap()
        .variant_diff
        .unwrap();
    assert_eq!(displayed.position.head_line, Some(address));
    assert!(displayed.position.column.is_some_and(|n| n > 1));
    assert_eq!(displayed.summary, pair.summary);
    close_window(gui, root, &win);
}

#[test]
fn compare_methods_checks_overload_target_and_view_before_opening_in_place() {
    use teamy_git::operations::SessionMethodsReport;
    use teamy_git_jar::fixtures::jar;
    use teamy_git_jar::fixtures::literal_counter;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let path = "demo/Counter.class";
    write_jars(root);
    let open = |id| {
        let _: ReviewOpenReport = json(
            root,
            &[
                "review",
                "jars",
                "--base",
                "base.jar",
                "--head",
                "head.jar",
                "--session",
                id,
            ],
        );
    };
    open("input");
    for (file, value) in [("base.jar", 42), ("head.jar", 43)] {
        let archive = jar(&[(path, &literal_counter(value, false))]).unwrap();
        fs::write(root.join(file), archive).unwrap();
    }
    open("literal");
    let (gui, win) = registered(root, empty_window(root));
    let sessions = ["--session", "input", "--session", "literal", "--path", path];
    let cli: SessionMethodsReport = json(root, &[&["session", "methods"][..], &sessions].concat());
    let all = ["window", "compare-methods", "--window", &win];
    let invalid = |args: &[&str]| !run(root, &[&all[..], args].concat()).status.success();
    assert!(invalid(&[]));
    let before: LiveWindowSnapshot = json(
        root,
        &[&["window", "compare", "--window", &win][..], &sessions].concat(),
    );
    let shot = capture(root, &win, "entries.png");
    let call = |args: &[&str]| json::<LiveWindowSnapshot>(root, &[&all[..], args].concat());
    let methods = |args: &[&str]| call(args).compare_picker.unwrap().methods.unwrap();
    let both = methods(&["--path", path]);
    assert_eq!(both.total_methods, 2);
    assert_eq!(both.every_count, 0);
    assert_eq!(both.selected.as_ref(), cli.methods.first());
    assert_ne!(capture(root, &win, "methods.png").sha256, shot.sha256);
    assert_eq!(methods(&["--coverage", "every"]).matching_methods, 0);
    let display = ["--method", "value", "--descriptor", "()I"];
    let chosen = methods(
        &[
            &["--coverage", "subset", "--query", "CONSTANT"][..],
            &display,
        ]
        .concat(),
    );
    assert_eq!(chosen.matching_methods, 1);
    let selected = chosen.selected.as_ref().unwrap();
    assert_eq!(selected.method.descriptor, "()I");
    assert_eq!(selected.changes[0].session_id.as_str(), "literal");
    let visit = ["--open", "literal", "--path", path, "--if-revision", "1"];
    assert!(invalid(&visit));
    assert!(invalid(
        &[&visit[..], &["--method", "value", "--descriptor", "(I)I"]].concat()
    ));
    for (id, entry, rev) in [
        ("input", path, "1"),
        ("literal", path, "2"),
        ("literal", "demo/Shifted.class", "1"),
    ] {
        assert!(invalid(
            &[
                &["--open", id, "--path", entry, "--if-revision", rev][..],
                &display
            ]
            .concat()
        ));
    }
    let state: LiveWindowSnapshot = json(root, &["window", "show", "--window", &win]);
    assert_eq!(state.state, before.state);
    assert_eq!(state.compare_picker.unwrap().methods.unwrap(), chosen);
    let back = call(&["--dismiss"]).compare_picker.unwrap();
    assert!(back.methods.is_none());
    assert_eq!(back.selected, before.compare_picker.unwrap().selected);
    methods(&display);
    let after = call(&[&visit[..], &display].concat());
    assert_eq!(after.window_id.as_str(), win);
    assert!(after.compare_picker.is_none());
    assert_eq!(after.jar.unwrap().kind, JarKind::Unclassified);
    assert_eq!(
        after.class_selection.unwrap().method.as_ref(),
        Some(&selected.method)
    );
    assert!(after.source_position.unwrap().head_line.is_some());
    close_window(gui, root, &win);
}
