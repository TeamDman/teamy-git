#[path = "support/draft_export.rs"]
mod draft_export;
use facet::Facet;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;
use teamy_git::domain::DraftStaleness;
use teamy_git::domain::RenderMode;
use teamy_git::domain::StateProvenance;
use teamy_git::operations::*;
use teamy_git_fixtures::annotated_tag;
use teamy_git_fixtures::commit;
use teamy_git_fixtures::init;
use teamy_git_fixtures::resolve;
use teamy_git_fixtures::snapshot;
use tempfile::TempDir;

const QUOTE: &str = "private-source";
const CONTEXT: &str = "private-context";
const BODY: &str = "stdin-secret 🦀\n";
const FILE_BODY: &str = "file-secret\n";
const EDIT: &str = "edited-secret\n\n";
const FILE: &str = "review.md";

fn cli(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_teamy-git"));
    cmd.current_dir(root)
        .env("TEAMY_GIT_HOME", root.join("home"))
        .env("TEAMY_GIT_CACHE", root.join("cache"))
        .env_remove("RUST_LOG")
        .args(["--log-file", "events.ndjson"]);
    cmd
}

fn empty(path: &Path) -> bool {
    !path.exists() || fs::read_dir(path).unwrap().next().is_none()
}

#[test]
fn help_has_no_side_effects() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    for command in [
        "",
        "review open",
        "session show",
        "files list",
        "view select-file",
        "draft create",
        "draft get",
        "draft export",
    ] {
        let output = cli(root)
            .args(command.split_whitespace())
            .arg("--help")
            .output()
            .unwrap();
        assert!(output.status.success(), "{command}: {output:?}");
        assert_ne!(output.stdout, []);
        assert!(!root.join("events.ndjson").exists());
        assert!(empty(&root.join("home")));
        assert!(empty(&root.join("cache")));
    }
}

#[test]
fn missing_scroll_destination_names_the_supported_flags() {
    let temp = TempDir::new().unwrap();
    for (target, flag) in [("view", "--session"), ("window", "--window")] {
        let output = cli(temp.path())
            .args([
                target,
                "explorer",
                "scroll",
                flag,
                "A",
                "--if-revision",
                "1",
            ])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        for option in ["--rows", "--to", "--folder"] {
            assert!(error.contains(option), "{target} lost {option}: {error}");
        }
    }
}

#[test]
fn revision_search_keeps_full_refs_and_pages_past_an_empty_result() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::write(repo.join("a"), "before").unwrap();
    let base = commit(&repo);
    annotated_tag(&repo, "v4.34.0-1.21.1");
    fs::write(repo.join("a"), "after").unwrap();
    let head = commit(&repo);
    let before = snapshot(&repo);
    let inspect = |extra: &[&str]| {
        json::<RepoInspectReport>(
            root,
            &[
                &["repo", "inspect", "--repo", "repo", "--limit", "1"][..],
                extra,
            ]
            .concat(),
            None,
        )
    };
    let tags = inspect(&["--kind", "tag", "--query", "1.21 v4.34"]);
    assert_eq!(tags.references, ["refs/tags/v4.34.0-1.21.1"]);
    assert_eq!(tags.commits, []);
    assert_eq!(tags.next, None);
    let main = inspect(&["--kind", "branch", "--query", "MAIN"]);
    assert_eq!(main.references, ["refs/heads/main"]);
    assert_eq!(main.commits, []);
    let terms = format!("FIXTURE {}", base.to_uppercase());
    let missed = inspect(&["--query", &terms]);
    assert!(missed.commits.is_empty() && missed.references.is_empty());
    let next = missed.next.unwrap();
    assert_eq!(next.as_str(), base);
    let found = inspect(&["--from", next.as_str(), "--query", &terms]);
    assert_eq!(found.commits.len(), 1);
    assert_eq!(found.commits[0].id.as_str(), base);
    let latest = inspect(&["--kind", "commit"]);
    assert_eq!(latest.commits[0].id.as_str(), head);
    assert_eq!(latest.references, Vec::<String>::new());
    assert_eq!(before, snapshot(&repo));
}

#[test]
fn browse_history_and_pin_local_names_without_modifying_checkout() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    fs::create_dir(root.join("other")).unwrap();
    init(&repo);
    fs::write(repo.join("a"), "before\n").unwrap();
    let base = commit(&repo);
    annotated_tag(&repo, "v1");
    fs::write(repo.join("a"), "after\n").unwrap();
    let head = commit(&repo);
    let before = snapshot(&repo);
    let dirs: RepoBrowseReport = json(root, &["repo", "browse"], None);
    assert_eq!(dirs.folders.len(), 2);
    assert_eq!(dirs.folders[0].name, "other");
    assert!(!dirs.folders[0].git_marker);
    assert!(dirs.folders[1].git_marker);
    let first: RepoInspectReport = json(
        root,
        &["repo", "inspect", "--repo", "repo", "--limit", "1"],
        None,
    );
    assert_eq!(first.branch.as_deref(), Some("main"));
    assert_eq!(first.references, ["refs/heads/main", "refs/tags/v1"]);
    assert_eq!(first.commits.len(), 1);
    assert_eq!(first.commits[0].id.as_str(), head);
    assert_eq!(first.commits[0].author, "Fixture");
    let next = first.next.unwrap();
    assert_eq!(next.as_str(), base);
    let second: RepoInspectReport = json(
        root,
        &["repo", "inspect", "--repo", "repo", "--from", next.as_str()],
        None,
    );
    assert_eq!(second.commits.len(), 1);
    assert_eq!(second.next, None);
    for (a, b) in [
        ("HEAD^", "HEAD"),
        ("v1", "main"),
        (&base[..10], &head[..10]),
    ] {
        let opened: ReviewOpenReport = json(
            root,
            &["review", "open", "--repo", "repo", "--base", a, "--head", b],
            None,
        );
        assert_eq!(opened.comparison.base.as_str(), base);
        assert_eq!(opened.comparison.head.as_str(), head);
    }
    reject(
        root,
        &[
            "review", "open", "--repo", "repo", "--base", "missing", "--head", "HEAD",
        ],
        None,
        "missing",
    );
    reject(
        root,
        &["repo", "inspect", "--repo", "repo", "--limit", "0"],
        None,
        "one commit",
    );
    assert!(before == snapshot(&repo), "browsing changed the checkout");
}

fn run(root: &Path, args: &[&str], input: Option<&str>) -> Output {
    let mut child = cli(root)
        .args(["--output-format", "json"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(text) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    let log = fs::read_to_string(root.join("events.ndjson")).unwrap();
    if output.status.success() && args.starts_with(&["draft", "create"]) {
        assert!(log.contains("saved local review draft"));
        assert!(String::from_utf8_lossy(&output.stderr).contains("saved local review draft"));
    }
    for private in [
        QUOTE,
        CONTEXT,
        "stdin-secret",
        "file-secret",
        "edited-secret",
    ] {
        assert!(!log.contains(private));
        assert!(!String::from_utf8_lossy(&output.stderr).contains(private));
        let reveals = args.starts_with(&["draft", "get"])
            || (args.starts_with(&["draft", "export"]) && !args.contains(&"--out"));
        if !reveals {
            assert!(!String::from_utf8_lossy(&output.stdout).contains(private));
        }
    }
    output
}

fn json<T: Facet<'static>>(root: &Path, args: &[&str], input: Option<&str>) -> T {
    let output = run(root, args, input);
    assert!(
        output.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    facet_json::from_str(&String::from_utf8(output.stdout).unwrap()).unwrap()
}

fn reject(root: &Path, args: &[&str], input: Option<&str>, reason: &str) {
    let output = run(root, args, input);
    assert!(!output.status.success());
    assert_eq!(output.stdout, []);
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(diagnostic.contains(reason), "{diagnostic}");
}

fn check_views(root: &Path, id: &str) {
    let second: ViewShowReport = json(
        root,
        &["view", "open", "--session", id, "--view", "second"],
        None,
    );
    assert_eq!(second.view_revision.value(), 1);
    assert_ne!(second.selected_file.as_ref().unwrap().as_str(), FILE);
    let selected: ViewShowReport = json(
        root,
        &[
            "view",
            "select-file",
            "--session",
            id,
            "--path",
            FILE,
            "--if-revision",
            "1",
        ],
        None,
    );
    assert_eq!(selected.selected_file.unwrap().as_str(), FILE);
    assert_eq!(selected.view_revision.value(), 2);
    let hidden: ViewShowReport = json(
        root,
        &[
            "view",
            "explorer",
            "set",
            "--session",
            id,
            "--visibility",
            "hide",
            "--if-revision",
            "2",
        ],
        None,
    );
    assert!(!hidden.explorer_visible);
    assert_eq!(hidden.view_revision.value(), 3);
    let plain: ViewShowReport = json(
        root,
        &[
            "view",
            "render-mode",
            "set",
            "--session",
            id,
            "--mode",
            "plain-source",
            "--if-revision",
            "3",
        ],
        None,
    );
    assert_eq!(plain.render_mode, RenderMode::PlainSource);
    assert_eq!(plain.view_revision.value(), 4);
    assert_eq!(
        plain,
        json::<ViewShowReport>(root, &["view", "show", "--session", id], None)
    );
    assert_eq!(
        second,
        json::<ViewShowReport>(
            root,
            &["view", "show", "--session", id, "--view", "second"],
            None
        )
    );
    reject(
        root,
        &["review", "gui", "--session", id, "--view", "missing"],
        None,
        "view missing not found",
    );
    reject(
        root,
        &["review", "gui", "--session", "absent"],
        None,
        "session absent not found",
    );
}

fn removed_files(root: &Path) -> ReviewOpenReport {
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::write(repo.join(FILE), format!("π {QUOTE}\r\n{CONTEXT}")).unwrap();
    fs::write(repo.join("gone"), "old\n").unwrap();
    fs::write(repo.join("image"), [0, 5]).unwrap();
    let base = commit(&repo);
    fs::write(repo.join(FILE), "new").unwrap();
    fs::remove_file(repo.join("gone")).unwrap();
    fs::remove_file(repo.join("image")).unwrap();
    let head = commit(&repo);
    json(
        root,
        &[
            "review", "open", "--repo", "repo", "--base", &base, "--head", &head,
        ],
        None,
    )
}

#[test]
fn base_comments_validate_the_pinned_side_even_after_a_file_disappears() {
    use teamy_git::domain::DiffSide;
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let opened = removed_files(root);
    let id = opened.session_id.as_str();
    let listed: FilesListReport = json(root, &["files", "list", "--session", id], None);
    let file = |path: &str| {
        listed
            .files
            .iter()
            .find(|f| f.path.as_str() == path)
            .unwrap()
    };
    let base_blob = |path: &str| file(path).base_blob_id.as_ref().unwrap().as_str();
    let create = |[path, side, blob, start, end, revision]: [&str; 6], reason: Option<&str>| {
        let args = [
            "draft",
            "create",
            "--session",
            id,
            "--path",
            path,
            "--side",
            side,
            "--blob-id",
            blob,
            "--byte-start",
            start,
            "--byte-end",
            end,
            "--if-revision",
            revision,
            "--body-stdin",
        ];
        if let Some(reason) = reason {
            reject(root, &args, Some(BODY), reason);
            return None;
        }
        let reply: DraftCreateReport = json(root, &args, Some(BODY));
        assert_eq!(reply.draft.side, DiffSide::Base);
        let detail: DraftDetail = json(
            root,
            &[
                "draft",
                "get",
                "--session",
                id,
                "--draft",
                reply.draft.draft_id.as_str(),
            ],
            None,
        );
        assert_eq!(detail.anchor.side, DiffSide::Base);
        assert_eq!(detail.staleness, DraftStaleness::Fresh);
        assert_eq!(detail.lines, reply.draft.lines);
        assert_eq!(detail.lines.unwrap().start_line, 1);
        assert_eq!(detail.anchor.blob_id.as_str(), blob);
        Some(detail.anchor)
    };
    let initial = snapshot(&root.join("home"));
    let wrong = file(FILE).head_blob_id.as_ref().unwrap();
    create(
        [FILE, "base", wrong.as_str(), "0", "3", "1"],
        Some("mismatched base blob"),
    );
    create(
        [FILE, "base", base_blob(FILE), "1", "3", "1"],
        Some("invalid byte range"),
    );
    create(
        ["gone", "head", base_blob("gone"), "0", "3", "1"],
        Some("mismatched head blob"),
    );
    create(
        ["image", "base", base_blob("image"), "0", "1", "1"],
        Some("BinaryContent"),
    );
    assert_eq!(snapshot(&root.join("home")), initial);
    let end = (3 + QUOTE.len()).to_string();
    let anchor = create([FILE, "base", base_blob(FILE), "3", &end, "1"], None).unwrap();
    assert_eq!(anchor.rendered_quote, QUOTE);
    assert_eq!(anchor.context_before, "π ");
    assert_eq!(anchor.context_after, format!("\r\n{CONTEXT}"));
    let gone = create(["gone", "base", base_blob("gone"), "0", "3", "2"], None).unwrap();
    assert_eq!(gone.raw_source_slice, "old");
    let drafts: DraftListReport = json(root, &["draft", "list", "--session", id], None);
    assert_eq!(drafts.drafts.len(), 2);
    assert!(
        drafts
            .drafts
            .iter()
            .all(|d| d.side == DiffSide::Base && d.staleness == DraftStaleness::Fresh)
    );
}

fn check_drafts(root: &Path, id: &str, blob: &str) -> String {
    fs::write(root.join("body.txt"), FILE_BODY).unwrap();
    let end = QUOTE.len().to_string();
    let create_args = |revision| {
        [
            "draft",
            "create",
            "--session",
            id,
            "--path",
            FILE,
            "--blob-id",
            blob,
            "--byte-start",
            "0",
            "--byte-end",
            end.as_str(),
            "--if-revision",
            revision,
        ]
    };
    let create = create_args("1");
    let both = ["--body-stdin", "--body-file", "body.txt"];
    let reason = "exactly one";
    reject(root, &create, None, reason);
    reject(root, &[&create[..], &both].concat(), None, reason);
    let first: DraftCreateReport =
        json(root, &[&create[..], &["--body-stdin"]].concat(), Some(BODY));
    assert_eq!(first.session_revision.value(), 2);
    let draft = first.draft.draft_id.as_str();
    let get = ["draft", "get", "--session", id, "--draft", draft];
    let detail: DraftDetail = json(root, &get, None);
    assert_eq!(detail.body, BODY);
    assert_eq!(detail.anchor.raw_source_slice, QUOTE);
    assert_eq!(detail.anchor.rendered_quote, QUOTE);
    assert_eq!(detail.anchor.blob_id.as_str(), blob);
    assert_eq!(detail.anchor.path.as_str(), FILE);
    let from_file = create_args("2");
    let second: DraftCreateReport = json(
        root,
        &[&from_file[..], &["--body-file", "body.txt"]].concat(),
        None,
    );
    assert_eq!(second.session_revision.value(), 3);
    let file_detail: DraftDetail = json(
        root,
        &[
            "draft",
            "get",
            "--session",
            id,
            "--draft",
            second.draft.draft_id.as_str(),
        ],
        None,
    );
    assert_eq!(file_detail.body, FILE_BODY);
    let update = [
        "draft",
        "update",
        "--session",
        id,
        "--draft",
        draft,
        "--if-revision",
        "3",
    ];
    reject(root, &update, None, reason);
    reject(root, &[&update[..], &both].concat(), None, reason);
    let edit = [&update[..], &["--body-stdin"]].concat();
    let updated: DraftUpdateReport = json(root, &edit, Some(EDIT));
    assert_eq!(updated.session_revision.value(), 4);
    reject(root, &edit, Some(BODY), "revision");
    let latest: DraftDetail = json(root, &get, None);
    assert_eq!(latest.body, EDIT);
    assert_eq!(latest.anchor, detail.anchor);
    let sessions: SessionListReport = json(root, &["session", "list"], None);
    assert_eq!(sessions.sessions.len(), 1);
    assert_eq!(sessions.sessions[0].draft_count, 2);
    assert_eq!(sessions.sessions[0].session_id.as_str(), id);
    let session: SessionShowReport = json(root, &["session", "show", "--session", id], None);
    assert_eq!(session.session_revision.value(), 4);
    let list: DraftListReport = json(root, &["draft", "list", "--session", id], None);
    assert_eq!(list.drafts, session.drafts);
    assert_eq!(list.drafts.len(), 2);
    assert!(
        list.drafts
            .iter()
            .all(|d| d.staleness == DraftStaleness::Fresh)
    );
    draft.to_owned()
}

fn check_comparison(root: &Path, id: &str, draft: &str, base: &str, next: &str) {
    let changed: SessionShowReport = json(
        root,
        &[
            "session",
            "update-comparison",
            "--session",
            id,
            "--base",
            base,
            "--merge-base",
            base,
            "--head",
            next,
            "--if-revision",
            "4",
        ],
        None,
    );
    assert_eq!(changed.session_revision.value(), 5);
    let list = ["draft", "list", "--session", id];
    let stale: DraftListReport = json(root, &list, None);
    assert_eq!(stale.drafts.len(), 2);
    assert!(
        stale
            .drafts
            .iter()
            .all(|d| d.staleness == DraftStaleness::StaleComparisonChanged)
    );
    let detail: DraftDetail = json(
        root,
        &["draft", "get", "--session", id, "--draft", draft],
        None,
    );
    assert_eq!(detail.staleness, DraftStaleness::StaleComparisonChanged);
    assert_eq!(detail.body, EDIT);
    let deleted: DraftDeleteReport = json(
        root,
        &[
            "draft",
            "delete",
            "--session",
            id,
            "--draft",
            draft,
            "--if-revision",
            "5",
        ],
        None,
    );
    assert_eq!(deleted.session_revision.value(), 6);
    let remaining: DraftListReport = json(root, &list, None);
    assert_eq!(remaining.drafts.len(), 1);
    assert_ne!(remaining.drafts[0].draft_id.as_str(), draft);
}

#[test]
fn headless_review_preserves_source_and_private_text() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let repo = root.join("repo");
    fs::create_dir(&repo).unwrap();
    init(&repo);
    fs::write(repo.join("a.md"), "base\n").unwrap();
    let base = commit(&repo);
    fs::write(repo.join("a.md"), "changed\n").unwrap();
    fs::write(repo.join(FILE), format!("{QUOTE} {CONTEXT}\n")).unwrap();
    fs::write(repo.join("binary"), [0, 1, 2]).unwrap();
    let head = commit(&repo);
    let blob = resolve(&repo, "HEAD:review.md");
    fs::write(repo.join("a.md"), "next\n").unwrap();
    let next = commit(&repo);
    assert_eq!(blob, resolve(&repo, "HEAD:review.md"));
    let before = snapshot(&repo);
    let opened: ReviewOpenReport = json(
        root,
        &[
            "review",
            "open",
            "--repo",
            repo.to_str().unwrap(),
            "--base",
            &base,
            "--head",
            &head,
        ],
        None,
    );
    let id = opened.session_id.as_str();
    assert_eq!(opened.view_id.as_str(), "default");
    assert_eq!(opened.session_revision.value(), 1);
    assert_eq!(opened.view_revision.value(), 1);
    assert_eq!(opened.provenance, StateProvenance::Saved);
    let files: FilesListReport = json(root, &["files", "list", "--session", id], None);
    let log = fs::read_to_string(root.join("events.ndjson")).unwrap();
    for phase in [
        "list_changes",
        "compare_pinned_trees",
        "diff_trees",
        "summarize_changed_blobs",
        "emit_command_output",
    ] {
        let name = format!(r#""span":{{"name":"{phase}"}}"#);
        assert!(
            log.lines().any(|line| line.contains(&name)
                && line.contains("time.busy")
                && line.contains("time.idle")),
            "no timing for {phase}"
        );
    }
    let flags: BTreeMap<_, _> = files
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.anchorable))
        .collect();
    assert_eq!(
        flags,
        BTreeMap::from([("a.md", true), (FILE, true), ("binary", false)])
    );
    check_views(root, id);
    let filtered: FilesListReport = json(
        root,
        &[
            "files",
            "list",
            "--session",
            id,
            "--query",
            "REVIEW md",
            "--kind",
            "added",
        ],
        None,
    );
    assert_eq!(filtered.files.len(), 1);
    assert_eq!(filtered.files[0].path.as_str(), FILE);
    let draft = check_drafts(root, id, &blob);
    check_comparison(root, id, &draft, &base, &next);

    assert!(empty(&root.join("cache")));
    assert!(before == snapshot(&repo), "fixture repository changed");
}

#[test]
fn local_ranking_requires_opt_in_and_does_not_log_source_on_errors() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("old")).unwrap();
    fs::create_dir(root.join("new")).unwrap();
    fs::write(
        root.join("new/One.java"),
        format!("class One {{\n  void pick() {{}}\n  void run() {{pick();}} // {CONTEXT}\n}}"),
    )
    .unwrap();
    fs::write(root.join("new/Two.java"), "class Two { void pick() {} }").unwrap();
    let opened: ReviewOpenReport = json(
        root,
        &["review", "folders", "--base", "old", "--head", "new"],
        None,
    );
    let args = [
        "files",
        "definitions",
        "--session",
        opened.session_id.as_str(),
        "--symbol",
        "pick",
    ];
    let result: FilesDefinitionsReport = json(root, &args, None);
    assert_eq!(result.definitions.len(), 2);
    assert!(result.recommendation.is_none());
    let check = |extra: &[&str], reason: &str| {
        let output = cli(root)
            .env("TEAMY_GIT_LLM_EXE", root.join("missing.exe"))
            .args(args)
            .args(extra)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(reason),
            "{output:?}"
        );
        for bytes in [
            output.stdout,
            output.stderr,
            fs::read(root.join("events.ndjson")).unwrap(),
        ] {
            assert!(!String::from_utf8_lossy(&bytes).contains(CONTEXT));
        }
    };
    check(&["--rank"], "requires");
    check(
        &["--rank", "--from", "One.java", "--line", "1"],
        "does not contain",
    );
    check(
        &["--rank", "--from", "One.java", "--line", "3"],
        "TEAMY_GIT_LLM_EXE",
    );
}

#[test]
fn checks_report_removed_and_added_evidence_in_the_original_order() {
    use teamy_git::domain::DiffSide;
    use teamy_git_checks::ReviewTopic;
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("old")).unwrap();
    fs::create_dir(root.join("new")).unwrap();
    fs::write(
        root.join("old/One.java"),
        "class One {\n if (n == 0) return;\n run();\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("new/One.java"),
        format!("class One {{\n run();\n log.info(\"{CONTEXT}\" + password);\n}}\n"),
    )
    .unwrap();
    fs::write(
        root.join("new/Two.java"),
        "// TODO fix\nthrow new Error();\n",
    )
    .unwrap();
    fs::write(root.join("new/skip.java"), [0, 255, 0]).unwrap();
    let opened: ReviewOpenReport = json(
        root,
        &["review", "folders", "--base", "old", "--head", "new"],
        None,
    );
    fs::write(root.join("new/Two.java"), "changed after pinning").unwrap();
    let before = snapshot(&root.join("home"));
    let command = ["files", "checks", "--session", opened.session_id.as_str()];
    let checks =
        |extra: &[&str]| json::<FilesChecksReport>(root, &[&command[..], extra].concat(), None);
    let all = checks(&[]);
    assert_eq!(all.matching_files, 3);
    assert_eq!(all.files_checked, 2);
    assert_eq!(all.files_with_checks, 2);
    assert_eq!(all.checks.len(), 3);
    assert_eq!(all.skipped_throws, 1);
    assert_eq!(checks(&["--include-new-throws"]).checks.len(), 4);
    assert!(all.focus.is_none());
    let items = all
        .checks
        .iter()
        .map(|c| (c.number, c.side, c.line, c.change, c.topic))
        .collect::<Vec<_>>();
    assert_eq!(
        items,
        [
            (1, DiffSide::Base, 2, 1, ReviewTopic::Guard),
            (2, DiffSide::Head, 3, 2, ReviewTopic::SensitiveLog),
            (3, DiffSide::Head, 1, 1, ReviewTopic::Unfinished),
        ]
    );
    let filtered = checks(&["--topic", "unfinished"]);
    assert_eq!(filtered.checks, all.checks[2..]);
    assert_eq!(
        checks(&["--query", "one", "--kind", "modified"]).checks,
        all.checks[..2]
    );
    assert_eq!(
        checks(&["--path", "Two.java"]).checks[0].topic,
        ReviewTopic::Unfinished
    );
    reject(
        root,
        &[&command[..], &["--topic", "unfinished", "--focus", "TODO"]].concat(),
        None,
        "either",
    );
    assert!(
        before == snapshot(&root.join("home")),
        "Review checks changed the saved session."
    );
}

#[test]
fn search_counts_excerpts_and_anchors_follow_pinned_diff_order() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("old")).unwrap();
    fs::create_dir(root.join("new")).unwrap();
    fs::write(
        root.join("old/A.java"),
        "keep Needle\r\nπ Needle = old;\r\nend\r\n",
    )
    .unwrap();
    let head = "keep Needle\r\n🦀 Needle = new; // needle0\r\nend\r\n";
    fs::write(root.join("new/A.java"), head).unwrap();
    fs::write(
        root.join("new/B.java"),
        format!("needle x NEEdle{}", "界".repeat(160)),
    )
    .unwrap();
    fs::write(root.join("old/C.java"), "only Needle here").unwrap();
    fs::write(root.join("new/D.java"), [255, 0, 255]).unwrap();
    let opened: ReviewOpenReport = json(
        root,
        &["review", "folders", "--base", "old", "--head", "new"],
        None,
    );
    fs::write(root.join("new/A.java"), "gone").unwrap();
    let before = snapshot(&root.join("home"));
    let command = [
        "files",
        "search",
        "--session",
        opened.session_id.as_str(),
        "--text",
        "needle",
    ];
    let search =
        |more: &[&str]| json::<FilesSearchReport>(root, &[&command[..], more].concat(), None);
    let all = search(&[]);
    assert_eq!(all.matching_files, 4);
    assert_eq!(all.files_searched, 3);
    assert_eq!(all.files_with_matches, 3);
    assert_eq!(all.match_count, 7);
    let hits = &all.matches;
    assert_eq!(hits.len(), 7);
    assert_eq!(hits[0].head_line, Some(1));
    assert_eq!(hits[0].base_line, Some(1));
    assert_eq!(hits[1].base_line, Some(2));
    assert_eq!(hits[0].base_bytes, hits[0].head_bytes);
    assert_eq!(hits[1].head_bytes, None);
    let removed = hits[1].base_bytes.unwrap();
    assert_eq!((removed.start, removed.end), (16, 22));
    assert_eq!(hits[2].base_bytes, None);
    assert_eq!(hits[6].base_bytes.unwrap().start, 5);
    assert_eq!(hits[2].head_line, Some(2));
    assert_eq!(hits[2].column, 3);
    let bytes = hits[2].head_bytes.unwrap();
    assert_eq!((bytes.start, bytes.end), (18, 24));
    assert_eq!(&head[bytes.start..bytes.end], "Needle");
    assert_eq!(hits[3].column, 20);
    for hit in hits {
        let range = hit.preview_bytes;
        assert!(hit.preview[range.start..range.end].eq_ignore_ascii_case("needle"));
    }
    assert!(hits[4].preview.ends_with('…'));
    assert!(hits[4].preview.chars().count() <= 131);
    assert_eq!(hits[6].head_line, None);
    assert_eq!(hits[6].path.as_str(), "C.java");
    let page = search(&["--limit", "3", "--offset", "3"]);
    assert_eq!(page.matches, hits[3..6]);
    assert_eq!(page.match_count, all.match_count);
    assert_eq!(page.files_with_matches, 3);
    assert_eq!(search(&["--offset", "6"]).matches, hits[6..]);
    assert_eq!(search(&["--offset", &usize::MAX.to_string()]).matches, []);
    assert_eq!(search(&["--case-sensitive"]).match_count, 2);
    assert_eq!(search(&["--whole-word"]).match_count, 5);
    assert_eq!(search(&["--side", "head"]).match_count, 5);
    assert_eq!(search(&["--side", "base"]).match_count, 3);
    assert_eq!(search(&["--side", "base", "--changes-only"]).match_count, 2);
    assert_eq!(
        search(&["--changes-only", "--query", "A.java", "--kind", "modified"]).match_count,
        3
    );
    assert_eq!(search(&["--path", "B.java"]).match_count, 2);
    assert_eq!(search(&["--status", "reviewed"]).matching_files, 0);
    for bad in [
        ["--limit", "0"],
        ["--limit", "1001"],
        ["--side", "all"],
        ["--path", "absent"],
    ] {
        assert!(
            !run(root, &[&command[..], &bad].concat(), None)
                .status
                .success()
        );
    }
    assert!(
        before == snapshot(&root.join("home")),
        "Search modified a saved review."
    );
}
