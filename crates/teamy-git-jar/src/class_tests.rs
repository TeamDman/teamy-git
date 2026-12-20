use crate::archive::digest;
use crate::fixtures::counter;
use crate::fixtures::shifted;

#[test]
fn fixture_matches_javac_17_source_and_lines() {
    // SHA-256 of the independently compiled -g:lines,source class files.
    assert_eq!(
        digest(&counter(false)),
        "5a5d779a901e514363bc331138da43404571fbba9b0d6f9fe44d85fe59bc4408"
    );
    assert_eq!(
        digest(&counter(true)),
        "03288b4b97df08ee40f9198ddbaa257e9006317b1e224f245d4fae19cf2838dd"
    );
    assert_eq!(
        digest(&shifted(false)),
        "f91955e7a8366d5671ade44a43f2e2575b22d6f81e3c149cdcc6e973184193cd"
    );
    assert_eq!(
        digest(&shifted(true)),
        "fb80430180a5cafc23a1a606ea656db919b432f1332a50047fc7a23ba4097fb5"
    );
}

use crate::JarChange;
use crate::JarCounts;
use crate::JarKind;
use crate::MethodKind;
use crate::bytecode_diff;
use crate::class_evidence;
use crate::class_file::ClassFile;
use crate::compare_jars;
use crate::fixtures::review_jar;
use crate::line_proof::lines;
use eyre::Result;
use teamy_cancellation::CancellationToken;

#[test]
fn inventory_classifies_payloads_with_no_decompiler() -> Result<()> {
    let mut counts = JarCounts::default();
    let mut paths = Vec::new();
    let report = CancellationToken::new().with_scope(|scope| {
        compare_jars(&review_jar(false)?, &review_jar(true)?, &scope, |entry| {
            let change = JarChange::classify(&entry);
            counts.record(change.kind);
            paths.push((entry.path.to_owned(), change.kind));
            Ok(())
        })
    })?;
    assert_eq!(report.changed_payloads(), 3);
    assert_eq!(report.unchanged, 1);
    assert_eq!(counts.total(), 3);
    assert_eq!(
        paths,
        [
            ("assets/config.json".to_owned(), JarKind::Resource),
            ("demo/Counter.class".to_owned(), JarKind::Bytecode),
            ("demo/Shifted.class".to_owned(), JarKind::LineNumbersOnly),
        ]
    );
    Ok(())
}

#[test]
fn bytecode_selects_exact_overload_and_retains_instruction_bytes() -> Result<()> {
    let a = counter(false);
    let b = counter(true);
    let doc = bytecode_diff(Some(&a), Some(&b), None)?;
    let prepared = crate::ClassComparison::new(Some(&a), Some(&b));
    assert_eq!(prepared.evidence(), &doc.evidence);
    assert_eq!(prepared.bytecode(None)?, doc);
    assert_eq!(doc.evidence.summary.kind, JarKind::Bytecode);
    assert_eq!(doc.evidence.summary.bytecode_methods, 1);
    assert_eq!(doc.evidence.methods.len(), 1);
    let method = &doc.evidence.methods[0];
    assert_eq!(
        (method.name.as_str(), method.descriptor.as_str()),
        ("value", "(I)I")
    );
    assert!(method.code_changes.instructions);
    let before = doc.base.unwrap();
    let after = doc.head.unwrap();
    assert!(
        before
            .lines()
            .any(|s| s.contains("iconst_1") && s.ends_with(" 04"))
    );
    assert!(
        after
            .lines()
            .any(|s| s.contains("iconst_2") && s.ends_with(" 05"))
    );
    assert!(!before.contains("value()I"));
    let selected = bytecode_diff(Some(&a), Some(&b), Some(("value", "(I)I")))?;
    assert_eq!(after, selected.head.unwrap());
    let _ = bytecode_diff(Some(&a), Some(&b), Some(("value", "()I"))).unwrap_err();
    Ok(())
}

#[test]
fn raw_proof_accepts_only_exactly_the_six_line_number_bytes() -> Result<()> {
    let a = shifted(false);
    let b = shifted(true);
    let file = ClassFile::parse(&a)?;
    let allowed: Vec<_> = file
        .methods
        .values()
        .flat_map(lines)
        .flat_map(|line| [line.offset, line.offset + 1])
        .collect();
    assert_eq!(allowed.len(), 6);
    let doc = bytecode_diff(Some(&a), Some(&b), None)?;
    assert_eq!(doc.evidence.summary.kind, JarKind::LineNumbersOnly);
    assert_eq!(doc.evidence.summary.proven_line_cells, 3);
    assert_eq!(doc.evidence.methods.len(), 2);
    assert_eq!(doc.evidence.methods[1].proven_line_cells, 2);
    assert!(doc.head.unwrap().contains("@0004  line 6"));
    // A source line change plus any single non-cell mutation must fail closed.
    // Also try unsigned values well above the small fixture line numbers.
    for index in 0..b.len() {
        let mut next = b.clone();
        next[index] ^= 0x40;
        let change = class_evidence(Some(&a), Some(&next));
        assert_eq!(
            change.summary.kind == JarKind::LineNumbersOnly,
            allowed.contains(&index),
            "byte {index}"
        );
    }
    Ok(())
}

#[test]
fn malformed_identical_classes_need_no_inference_about_differences() {
    let same = crate::class_evidence(Some(b"?"), Some(b"?"));
    assert_eq!(same.summary.kind, crate::JarKind::Unchanged);
    assert!(same.summary.reason.is_some());
    let different = crate::class_evidence(Some(b"?"), Some(b"!"));
    assert_eq!(different.summary.kind, crate::JarKind::Unclassified);
    assert!(different.summary.reason.is_some());
}

#[test]
fn a_java_literal_may_carry_a_lone_surrogate_but_it_cannot_name_a_method() -> Result<()> {
    let bytes = [0, 3, 1, 0, 5, b'a', 0xed, 0xa0, 0x81, b'b', 8, 0, 1];
    let pool = Pool::read(&mut Reader::new(&bytes))?;
    let text = pool.describe(pool.get(2, &[8])?)?;
    assert!(text.contains("61 ed a0 81 62"));
    let _ = pool.utf8(1).unwrap_err();
    let mut invalid = bytes;
    invalid[9] = 0;
    let _ = Pool::read(&mut Reader::new(&invalid)).unwrap_err();
    let mut invalid = bytes;
    invalid[8] = 0xff;
    let _ = Pool::read(&mut Reader::new(&invalid)).unwrap_err();
    Ok(())
}

#[test]
fn unrecognized_attribute_and_code_changes_defeat_the_line_proof() -> Result<()> {
    let a = shifted(false);
    let mut b = shifted(true);
    let source = b.windows(12).position(|p| p == b"Shifted.java").unwrap();
    b[source] = b's';
    let evidence = class_evidence(Some(&a), Some(&b));
    assert_eq!(evidence.summary.kind, JarKind::Unclassified);
    assert_eq!(evidence.summary.proven_line_cells, 0);
    assert!(
        evidence
            .methods
            .iter()
            .all(|m| m.kind == MethodKind::Unclassified)
    );
    let op = b
        .windows(4)
        .position(|p| p == [0x1a, 5, 0x60, 0x3c])
        .unwrap();
    b[op + 1] = 6;
    let mixed = bytecode_diff(Some(&a), Some(&b), None)?;
    assert_eq!(mixed.evidence.summary.kind, JarKind::Bytecode);
    assert_eq!(mixed.evidence.summary.proven_line_cells, 0);
    assert_eq!(mixed.evidence.summary.bytecode_methods, 1);
    Ok(())
}

#[test]
fn matches_jvm_descriptor_and_preserves_mixed_signature_evidence() -> Result<()> {
    let a = counter(false);
    let mut b = a.clone();
    let descriptor = b.windows(4).position(|p| p == b"(I)I").unwrap();
    b[descriptor + 1] = b'B';
    let change = class_evidence(Some(&a), Some(&b));
    assert_eq!(change.summary.kind, JarKind::Signature);
    assert_eq!(change.methods.len(), 2);
    assert_eq!(change.methods[0].kind, MethodKind::Added);
    assert_eq!(change.methods[0].descriptor, "(B)I");
    assert_eq!(change.methods[1].kind, MethodKind::Removed);
    assert_eq!(change.methods[1].descriptor, "(I)I");
    let mut b = counter(true);
    let offset = ClassFile::parse(&b)?
        .methods
        .values()
        .find(|m| m.code.as_ref().unwrap().instructions.len() == 4)
        .unwrap()
        .offset;
    b[offset + 1] = 0x0a; // public static -> private static
    let change = class_evidence(Some(&a), Some(&b));
    assert!(change.summary.signature_changed);
    assert_eq!(change.summary.kind, JarKind::Bytecode);
    assert_eq!(change.methods.len(), 1);
    Ok(())
}

use crate::class_reader::Reader;
use crate::constant_pool::Pool;
use crate::instructions::boundaries;
use crate::instructions::instructions;
use crate::raw_class_diff;

#[test]
fn changed_literal_with_identical_opcodes_is_not_debug_only() -> Result<()> {
    use crate::fixtures::literal_counter;
    let a = literal_counter(42, false);
    let b = literal_counter(43, false);
    let change = bytecode_diff(Some(&a), Some(&b), None)?;
    assert_eq!(change.evidence.summary.kind, JarKind::Unclassified);
    assert_eq!(change.evidence.summary.bytecode_methods, 0);
    assert_eq!(change.evidence.methods.len(), 1);
    assert_eq!(change.evidence.summary.referenced_constant_methods, 1);
    assert!(change.evidence.methods[0].code_changes.referenced_constant);
    assert_eq!(
        change.evidence.methods[0].kind,
        MethodKind::ReferencedConstant
    );
    assert!(change.base.unwrap().contains("#16  int 42"));
    assert!(change.head.unwrap().contains("#16  int 43"));
    assert_eq!(
        change.evidence.methods[0].code_changes.first_constant_pc,
        Some(0)
    );
    assert_eq!(change.reference_head_line, None);
    let focused = bytecode_diff(Some(&a), Some(&b), Some(("value", "()I")))?;
    let line = focused.reference_head_line.unwrap();
    assert!(
        focused
            .head
            .unwrap()
            .lines()
            .nth(line - 1)
            .unwrap()
            .contains("#16  int 43")
    );
    Ok(())
}

#[test]
fn malformed_or_incomplete_classes_retain_raw_evidence() -> Result<()> {
    let a = shifted(false);
    assert_eq!(
        class_evidence(None, Some(&a)).summary.kind,
        JarKind::ClassAdded
    );
    assert_eq!(
        class_evidence(Some(&a), None).summary.kind,
        JarKind::ClassRemoved
    );
    for n in 0..a.len() {
        let report = class_evidence(Some(&a), Some(&a[..n]));
        assert_eq!(
            report.summary.kind,
            JarKind::Unclassified,
            "truncated to {n}"
        );
        assert!(report.summary.reason.is_some());
    }
    let mut b = shifted(true);
    b.push(0xff);
    let doc = bytecode_diff(Some(&a), Some(&b), None)?;
    assert_eq!(doc, raw_class_diff(Some(&a), Some(&b)));
    assert!(doc.head.unwrap().contains("ff"));
    let mut b = shifted(true);
    let offset = ClassFile::parse(&b)?
        .methods
        .values()
        .next()
        .map(|m| lines(m)[0].offset)
        .unwrap();
    b[offset - 1] = 2; // middle of invokespecial's two-byte operand
    let report = class_evidence(Some(&a), Some(&b));
    assert_eq!(report.summary.kind, JarKind::Unclassified);
    assert!(report.summary.reason.unwrap().contains("start_pc"));
    b[offset - 1] = 0;
    b[offset - 3] = 2; // wrong table count
    let report = class_evidence(Some(&a), Some(&b));
    assert_eq!(report.summary.kind, JarKind::Unclassified);
    assert!(
        report
            .summary
            .reason
            .unwrap()
            .contains("LineNumberTable length")
    );
    Ok(())
}

#[test]
fn variable_instruction_widths_and_branch_boundaries_are_checked() -> Result<()> {
    let pool = Pool::read(&mut Reader::new(&[0, 1]))?;
    let table = [
        0xaa, 0, 0, 0, 0, 0, 0, 20, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 20, 0xb1,
    ];
    let lookup = [
        3, 0xab, 0, 0, 0, 0, 0, 19, 0, 0, 0, 1, 0, 0, 0, 7, 0, 0, 0, 19, 0xb1,
    ];
    let wide = [0xc4, 0x84, 0, 1, 0, 1, 0xc4, 0x15, 0, 2, 0xac];
    for (code, expected) in [
        (table.as_slice(), vec![0, 20]),
        (&lookup, vec![0, 1, 20]),
        (&wide, vec![0, 6, 10]),
    ] {
        let starts = boundaries(code, &pool)?;
        let actual: Vec<_> = starts
            .iter()
            .enumerate()
            .filter_map(|(pc, b)| b.then_some(pc))
            .collect();
        assert_eq!(actual, expected);
        assert_eq!(instructions(code).count(), actual.len());
    }
    let mut bad = table;
    bad[19] = 19;
    let _ = boundaries(&bad, &pool).unwrap_err();
    let mut bad = lookup;
    bad[8..12].copy_from_slice(&i32::MAX.to_be_bytes());
    let _ = boundaries(&bad, &pool).unwrap_err();
    for bytes in [
        &[0xa7, 0, 2][..],
        &[0xca],
        &[0xbc, 42],
        &[0xc4, 0x00],
        &[0xc4, 0x84],
        &table[..19],
        &lookup[..19],
    ] {
        let _ = boundaries(bytes, &pool).unwrap_err();
    }
    Ok(())
}
