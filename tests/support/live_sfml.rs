use super::*;
use teamy_git::domain::ByteRange;
use teamy_git::domain::DiffLayout;
use teamy_git::domain::SyntaxKind;
use teamy_git::domain::WordWrap;

const PATH: &str = "copper.sfml";
const QUOTE: &str = "drawer α";

fn prepare(root: &Path) -> FilesDiffReport {
    let source = concat!(
        "NAME \"Café\"\nEVERY 10G+1 TICKS DO\n",
        "    OUTPUT 12 WITH #c:ingots/copper TO drawer ROUND ROBIN BY BLOCK ",
        "-- preserve the label \"drawer α\" across a wrapped line\n",
        "END\nINPUT \"🍒 unfinished -- quote"
    );
    fs::create_dir(root.join("base")).unwrap();
    fs::create_dir(root.join("head")).unwrap();
    fs::write(
        root.join("base").join(PATH),
        "NAME \"Café\"\r\nOUTPUT TO a\r\n",
    )
    .unwrap();
    fs::write(root.join("head").join(PATH), source).unwrap();
    let _: ReviewOpenReport = json(
        root,
        &[
            "review",
            "folders",
            "--session",
            "program",
            "--base",
            "base",
            "--head",
            "head",
        ],
    );
    let preview: FilesPreviewReport = json(
        root,
        &[
            "files",
            "preview",
            "--session",
            "program",
            "--path",
            PATH,
            "--syntax",
        ],
    );
    let diff: FilesDiffReport = json(
        root,
        &[
            "files",
            "diff",
            "--session",
            "program",
            "--path",
            PATH,
            "--syntax",
            "--eol",
            "ignore-crlf",
        ],
    );
    assert_eq!(diff.aligned_crlf_lines, 1);
    for row in &diff.lines {
        if let Some(n) = row.head_line {
            assert_eq!(row.syntax, preview.lines[n - 1].syntax);
        }
    }
    let end = preview.lines.last().unwrap();
    let literal = end.syntax.last().unwrap();
    assert_eq!(literal.kind, SyntaxKind::Literal);
    assert_eq!(
        literal.bytes.slice_utf8(&end.text).unwrap(),
        "\"🍒 unfinished -- quote"
    );
    diff
}

#[test]
fn wrapped_program_keeps_the_same_utf8_quote_after_reopen() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let diff = prepare(root);
    let line = diff
        .lines
        .iter()
        .find(|line| line.head_line == Some(3))
        .unwrap();
    let comment = line.syntax.last().unwrap();
    assert_eq!(comment.kind, SyntaxKind::Comment);
    let local = line.text.find(QUOTE).unwrap();
    let start = line.head_bytes.unwrap().start + local;
    let bytes = ByteRange::new(start, start + QUOTE.len()).unwrap();
    assert!(
        comment
            .bytes
            .contains_range(&ByteRange::new(local, local + QUOTE.len()).unwrap())
    );

    let (gui, win) = launch(root, "program");
    let call = |cmd: &[&str]| {
        json::<LiveWindowSnapshot>(root, &[&["window"][..], cmd, &["--window", &win]].concat())
    };
    let view = call(&[
        "diff",
        "set",
        "--if-revision",
        "1",
        "--wrap",
        "on",
        "--layout",
        "split",
        "--eol",
        "ignore-crlf",
    ]);
    let comment = call(&[
        "comment",
        "--path",
        PATH,
        "--blob-id",
        diff.head_blob_id.as_ref().unwrap().as_str(),
        "--byte-start",
        &bytes.start.to_string(),
        "--byte-end",
        &bytes.end.to_string(),
        "--body-stdin",
        "--if-revision",
        "1",
    ]);
    let editor = comment.editor.unwrap();
    assert_eq!(editor.byte_range, bytes);
    assert_eq!(comment.source_position.unwrap().head_line, Some(3));
    let saved = call(&[
        "editor",
        "--action",
        "save",
        "--if-edit",
        &editor.revision.to_string(),
    ]);
    let draft = saved.editor.unwrap().draft_id.unwrap();
    capture(root, &win, "saved.png");
    close_window(gui, root, &win);

    let (gui, win) = launch(root, "program");
    let reopened: LiveWindowSnapshot = json(
        root,
        &[
            "window",
            "comment",
            "--window",
            &win,
            "--draft",
            draft.as_str(),
            "--if-revision",
            "2",
        ],
    );
    assert_eq!(reopened.diff, view.diff);
    assert_eq!(reopened.diff.unwrap().layout, DiffLayout::Split);
    assert_eq!(reopened.diff.unwrap().wrap, WordWrap::On);
    assert_eq!(reopened.editor.unwrap().byte_range, bytes);
    let detail: DraftDetail = json(
        root,
        &[
            "draft",
            "get",
            "--session",
            "program",
            "--draft",
            draft.as_str(),
        ],
    );
    assert_eq!(detail.anchor.raw_source_slice, QUOTE);
    assert_eq!(detail.anchor.blob_id, diff.head_blob_id.unwrap());
    close_window(gui, root, &win);
}
