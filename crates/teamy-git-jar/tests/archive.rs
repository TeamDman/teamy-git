use eyre::Result;
use std::fs;
use std::io::Cursor;
use std::io::Write;
use teamy_cancellation::CancellationToken;
use teamy_git_jar::JarInventory;
use teamy_git_jar::compare_jars;
use teamy_git_jar::read_jar;
use zip::CompressionMethod;
use zip::DateTime;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn archive(entries: &[(&str, &[u8])], opts: SimpleFileOptions, comment: &str) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.set_comment(comment)?;
    for &(name, bytes) in entries {
        if name.ends_with('/') {
            zip.add_directory(name, opts)?;
        } else {
            zip.start_file(name, opts)?;
            zip.write_all(bytes)?;
        }
    }
    Ok(zip.finish()?.into_inner())
}

fn stored(entries: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    archive(
        entries,
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        "",
    )
}

fn deflated(entries: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    archive(
        entries,
        SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        "",
    )
}

fn compare(a: &[u8], b: &[u8]) -> Result<JarInventory> {
    CancellationToken::new().with_scope(|scope| compare_jars(a, b, &scope, |_| Ok(())))
}

#[test]
fn observes_raw_payloads_by_entry_name_ignoring_derived_offsets() -> Result<()> {
    let a = deflated(&[("a", b"short"), ("b", b"\x00\x01"), ("x/old", b"moved")])?;
    let b = deflated(&[
        ("x/new", b"moved"),
        ("a", b"a much longer value"),
        ("b", b"\x00\x01"),
    ])?;
    let mut names = vec![];
    let report = CancellationToken::new().with_scope(|scope| {
        compare_jars(&a, &b, &scope, |change| {
            assert!(!change.metadata);
            names.push(change.path.to_owned());
            if change.path == "a" {
                assert_eq!(change.base, Some(b"short".as_slice()));
                assert_eq!(change.head, Some(b"a much longer value".as_slice()));
            }
            Ok(())
        })
    })?;
    assert_eq!(names, ["a", "x/new", "x/old"]);
    assert_eq!(
        (
            report.modified,
            report.unchanged,
            report.added,
            report.removed
        ),
        (1, 1, 1, 1)
    );
    assert_eq!(report.metadata_path, None);
    assert_ne!(report.base.sha256, report.head.sha256);
    assert_eq!(report.base.expanded_bytes, 12);
    Ok(())
}

#[test]
fn separates_comment_timestamp_order_and_compression_from_payloads() -> Result<()> {
    let entries: &[(&str, &[u8])] = &[("a", b"abc"), ("b", b"xyz")];
    let a = stored(entries)?;
    let opts = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(DateTime::from_date_and_time(2024, 2, 1, 12, 0, 0)?);
    let b = archive(
        &[("b", b"xyz"), ("a", b"abc"), ("empty/", b"")],
        opts,
        "new",
    )?;
    let report = CancellationToken::new().with_scope(|scope| {
        compare_jars(&a, &b, &scope, |change| {
            assert!(change.metadata);
            let head = str::from_utf8(change.head.unwrap())?;
            for key in [
                "Archive comment",
                "2024-02-01",
                "Local order",
                "Directory order",
                "empty/",
            ] {
                assert!(head.contains(key), "{head}");
            }
            Ok(())
        })
    })?;
    assert_eq!(report.changed_payloads(), 0);
    assert_eq!(report.unchanged, 2);
    assert_eq!(report.head.directories, 1);
    assert_eq!(
        report.metadata_path.as_deref(),
        Some("@archive/ZIP metadata.txt")
    );
    let packed = compare(&a, &deflated(entries)?)?;
    assert_eq!(packed.unchanged, 2);
    assert_eq!(packed.metadata_path, report.metadata_path);
    Ok(())
}

#[test]
fn reserved_metadata_document_never_shadows_a_real_entry() -> Result<()> {
    let entries: &[(&str, &[u8])] = &[
        ("@archive/ZIP metadata.txt", b"real"),
        ("@archive-1", b"file"),
    ];
    let report = compare(&stored(entries)?, &deflated(entries)?)?;
    assert_eq!(
        report.metadata_path.as_deref(),
        Some("@archive-2/ZIP metadata.txt")
    );
    Ok(())
}

#[test]
fn identical_nested_stored_jars_and_streamed_entries_are_accepted() -> Result<()> {
    let mut zip = ZipWriter::new_stream(Vec::new());
    zip.start_file("hello", SimpleFileOptions::default())?;
    zip.write_all(b"hello")?;
    let inner = zip.finish()?.into_inner();
    for data in [
        stored(&[])?,
        stored(&[("META-INF/jars/nested.jar", &inner)])?,
        inner,
    ] {
        let report = compare(&data, &data)?;
        assert_eq!(report.changed_payloads(), 0);
        assert_eq!(report.metadata_path, None);
        assert_eq!(report.base, report.head);
    }
    Ok(())
}

#[test]
fn reads_one_file_image_and_interrupts_visits() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("input.jar");
    let a = stored(&[("a", b"1"), ("b", b"2")])?;
    let empty = stored(&[])?;
    fs::write(&path, &a)?;
    let data = CancellationToken::new().with_scope(|scope| read_jar(&path, &scope))?;
    fs::write(&path, &empty)?;
    assert_eq!(data, a);
    let mut count = 0;
    let err = CancellationToken::new()
        .with_scope(|scope| {
            compare_jars(&data, &empty, &scope, |_| {
                count += 1;
                scope.request_cancel("test cancelled");
                Ok(())
            })
        })
        .unwrap_err();
    assert!(err.to_string().contains("test cancelled"));
    assert_eq!(count, 1);
    Ok(())
}

fn rejected(bytes: &[u8], why: &str) {
    let error = compare(bytes, bytes).unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains(why), "{message}");
}

fn substitute(bytes: &mut [u8], from: &[u8], to: &[u8]) {
    assert_eq!(from.len(), to.len());
    for i in 0..=bytes.len() - from.len() {
        if bytes[i..].starts_with(from) {
            bytes[i..i + to.len()].copy_from_slice(to);
        }
    }
}

#[test]
fn refuses_duplicates_collisions_traversal_and_symbolic_links() -> Result<()> {
    let mut bytes = stored(&[("old", b"1"), ("new", b"2")])?;
    substitute(&mut bytes, b"old", b"new");
    rejected(&bytes, "Duplicate ZIP");
    rejected(&stored(&[("a", b""), ("a/b", b"")])?, "blocks");
    rejected(&stored(&[("a/", b""), ("a", b"")])?, "share the same path");
    for name in [
        "../bad", "/bad", ".gIT/a", "a/./b", "C:/bad", r"a\b", "a\nb", "a//b",
    ] {
        let ok = "x".repeat(name.len());
        let mut bytes = stored(&[(&ok, b"")])?;
        substitute(&mut bytes, ok.as_bytes(), name.as_bytes());
        rejected(&bytes, "Unsupported archive path");
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.add_symlink("link", "external", SimpleFileOptions::default())?;
    rejected(&zip.finish()?.into_inner(), "Unsupported or inconsistent");
    Ok(())
}

#[test]
fn rejects_conflicting_headers_bad_checksums_truncation_and_trailing_bytes() -> Result<()> {
    let original = stored(&[("a", b"abc")])?;
    let mut bytes = original.clone();
    bytes[30] = b'b';
    rejected(&bytes, "Conflicting ZIP entry name");
    let mut bytes = original.clone();
    bytes[14] ^= 1;
    rejected(&bytes, "Conflicting ZIP sizes or CRC");
    let mut bytes = original.clone();
    bytes[31] ^= 1;
    rejected(&bytes, "Invalid payload");
    for len in [0, 1, 4, 30, original.len() - 1] {
        rejected(&original[..len], "Invalid base JAR");
    }
    let mut bytes = original;
    bytes.push(0);
    rejected(&bytes, "Invalid base JAR");
    Ok(())
}

#[test]
fn bounds_declared_and_actual_uncompressed_length() -> Result<()> {
    for (size, reason) in [
        (u32::MAX, "exceeds 32 MiB"),
        (1, "exceeds the declared size"),
        (5, "Incomplete input"),
    ] {
        let mut bytes = deflated(&[("a", b"abc")])?;
        let central = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        bytes[22..26].copy_from_slice(&size.to_le_bytes());
        bytes[central + 24..central + 28].copy_from_slice(&size.to_le_bytes());
        rejected(&bytes, reason);
    }
    Ok(())
}
