use super::*;
use teamy_git::domain::DiffLine;
use teamy_git::domain::EolMode;

fn verify(lines: &[DiffLine], side: DiffSide, original: &str) {
    let mut reconstructed = String::new();
    let mut number = 0;
    for row in lines {
        let position = match side {
            DiffSide::Base => row.base_line,
            DiffSide::Head => row.head_line,
        };
        if let Some(n) = position {
            number += 1;
            assert_eq!(n, number);
            if let Some(range) = row.bytes(side) {
                assert_eq!(range.start, reconstructed.len());
                assert_eq!(&original[range.start..range.end], row.text);
                let first = row.selection(side, 0..1).unwrap();
                assert_eq!(
                    &original[first.start..first.end],
                    row.text.chars().next().unwrap().to_string()
                );
            } else {
                assert_eq!(row.text, "");
            }
            reconstructed.push_str(&row.text);
            let ending = match side {
                DiffSide::Base => row.base_ending.unwrap_or(row.ending),
                DiffSide::Head => row.ending,
            };
            reconstructed.push_str(match ending {
                LineEnding::Crlf => "\r\n",
                LineEnding::Lf => "\n",
                LineEnding::Missing => "",
            });
        }
    }
    assert_eq!(reconstructed, original);
}

#[test]
fn aligning_crlf_retains_both_raw_blobs_offsets_and_a_missing_final_newline() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let before = "class A {\r\n\r\né🔍\r\n int a;\r\n\tint b;\n}\r\nend\r\n";
    let after = "// hi\nclass A {\n\né🔍\n int c;\n\tint b;\r\n}\nend";
    source(
        root,
        "base",
        &[
            ("A.java", before.as_bytes()),
            ("extra", b"space \r\nx\ry\r\nz\r\r\n"),
        ],
    );
    source(
        root,
        "head",
        &[("A.java", after.as_bytes()), ("extra", b"space\nxy\nz\n")],
    );
    open_pair(root, &SessionStore::new(AppHome(root.join("home"))));
    let read = |path: &str, extra: &[&str]| {
        let prefix = [
            "files",
            "diff",
            "--session",
            "comparison",
            "--path",
            path,
            "--split",
            "--syntax",
        ];
        facet_json::from_slice::<FilesDiffReport>(&ok(root, &[&prefix[..], extra].concat()))
            .unwrap()
    };
    let raw = read("A.java", &[]);
    assert_eq!(raw.eol, EolMode::Exact);
    assert_eq!(raw.aligned_crlf_lines, 0);
    assert!(raw.lines.iter().all(DiffLine::is_change));
    assert_eq!(raw, read("A.java", &["--eol", "exact"]));
    let ignore = ["--eol", "ignore-crlf"];
    let aligned = read("A.java", &ignore);
    assert_eq!(aligned.eol, EolMode::IgnoreCrlf);
    assert_eq!(aligned.aligned_crlf_lines, 5);
    assert_eq!(aligned.lines.iter().filter(|l| l.is_change()).count(), 5);
    assert_eq!(aligned.lines[1].base_ending, Some(LineEnding::Crlf));
    assert_eq!(aligned.lines[1].ending, LineEnding::Lf);
    assert_eq!(aligned.lines.last().unwrap().ending, LineEnding::Missing);
    assert!(
        aligned.lines[1]
            .syntax
            .iter()
            .any(|s| s.kind == SyntaxKind::Keyword)
    );
    verify(&aligned.lines, DiffSide::Base, before);
    verify(&aligned.lines, DiffSide::Head, after);
    let folded = read("A.java", &["--eol", "ignore-crlf", "--context", "0"]);
    assert_eq!(folded.lines.len(), 5);
    assert_eq!(folded.aligned_crlf_lines, 5);
    assert_eq!(folded.split_rows.unwrap().len(), 3);
    assert!(read("extra", &ignore).lines.iter().all(DiffLine::is_change));
    assert_eq!(raw, read("A.java", &[]));
}

#[test]
fn versions_with_different_terminators_remain_distinct_entries() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    source(root, "base", &[("foo", b"original\n")]);
    for (side, text) in [("left", "é\r\nz\n"), ("right", "é\nz\r\n")] {
        source(root, side, &[("foo", text.as_bytes())]);
        ok(
            root,
            &[
                "review",
                "folders",
                "--session",
                side,
                "--base",
                "base",
                "--head",
                side,
            ],
        );
    }
    let out = ok(
        root,
        &[
            "files",
            "variants",
            "--left",
            "left",
            "--right",
            "right",
            "--path",
            "foo",
            "--eol",
            "ignore-crlf",
        ],
    );
    let report = facet_json::from_slice::<FilesVariantsReport>(&out).unwrap();
    assert!(!report.same_entry);
    assert_eq!(report.summary.change_count, 0);
    assert_eq!(report.summary.aligned_crlf_lines, 2);
    assert_eq!(report.lines.len(), 2);
    verify(&report.lines, DiffSide::Base, "é\r\nz\n");
    verify(&report.lines, DiffSide::Head, "é\nz\r\n");
}
