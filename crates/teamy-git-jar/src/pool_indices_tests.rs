use super::JarKind;
use super::MethodKind;
use super::PoolIndexChanges;
use super::bytecode_diff;
use super::class_reader::Reader;
use super::constant_pool::Pool;
use super::fixtures::counter;
use super::pool_indices::PoolComparison;
use eyre::Result;

#[test]
fn reindexed_constructor_keeps_its_bytecode_evidence() -> Result<()> {
    let a = counter(false);
    let mut b = a.clone();
    let call = b.windows(3).position(|w| w == [0xb7, 0, 1]).unwrap();
    b[call + 2] = 16;
    let end = b.windows(12).position(|w| w == b"Counter.java").unwrap() + 12;
    b[9] = 19;
    // Duplicate Methodref, Class and NameAndType slots with different indices.
    b.splice(end..end, [10, 0, 17, 0, 18, 7, 0, 4, 12, 0, 5, 0, 6]);
    let diff = bytecode_diff(Some(&a), Some(&b), None)?;
    assert_eq!(diff.evidence.summary.kind, JarKind::Bytecode);
    assert_eq!(diff.evidence.summary.proven_line_cells, 0);
    assert_eq!(diff.evidence.methods.len(), 1);
    let method = &diff.evidence.methods[0];
    assert_eq!(method.kind, MethodKind::Bytecode);
    assert!(method.code_changes.instructions);
    let indices = method.code_changes.pool_indices_only.as_ref().unwrap();
    assert!(indices.same_symbols());
    assert_eq!(indices.first_changed_symbol_pc, None);
    assert_eq!(indices.references, 1);
    assert_eq!(indices.changed_indices, 1);
    assert!(diff.base.unwrap().contains("b7 00 01"));
    assert!(diff.head.unwrap().contains("b7 00 10"));
    // Methodref now names a different class, while the opcode is unchanged.
    b[end + 7] = 8;
    let other = bytecode_diff(Some(&a), Some(&b), None)?;
    let indices = other.evidence.methods[0]
        .code_changes
        .pool_indices_only
        .as_ref()
        .unwrap();
    assert!(!indices.same_symbols());
    assert_eq!(indices.changed_symbols, 1);
    assert_eq!(indices.first_changed_symbol_pc, Some(1));
    assert_eq!(other.reference_head_line, None);
    let focused = bytecode_diff(Some(&a), Some(&b), Some(("<init>", "()V")))?;
    let row = focused.reference_head_line.unwrap() - 1;
    assert!(
        focused
            .head
            .unwrap()
            .lines()
            .nth(row)
            .unwrap()
            .contains("0001  invokespecial")
    );
    Ok(())
}

#[test]
fn unchanged_operands_also_participate_and_dynamic_references_are_unresolved() -> Result<()> {
    let bytes = [
        0, 10, 3, 0, 0, 0, 42, 3, 0, 0, 0, 42, 3, 0, 0, 0, 99, 1, 0, 1, b'f', 1, 0, 3, b'(', b')',
        b'V', 12, 0, 4, 0, 5, 18, 0, 0, 0, 6, 18, 0, 1, 0, 6, 17, 0, 2, 0, 6,
    ];
    let mut updated = bytes;
    updated[16] = 100;
    let a = Pool::read(&mut Reader::new(&bytes))?;
    let b = Pool::read(&mut Reader::new(&updated))?;
    let cmp = PoolComparison::new(&a, &b);
    let before = [0x12, 1, 0x13, 0, 3, 0xba, 0, 7, 0, 0, 0x12, 9];
    let after = [0x12, 2, 0x13, 0, 3, 0xba, 0, 8, 0, 0, 0x12, 9];
    let evidence = cmp.indices_only(&before, &after).unwrap();
    assert_eq!(
        evidence,
        PoolIndexChanges {
            references: 4,
            changed_indices: 2,
            changed_symbols: 1,
            first_changed_symbol_pc: Some(2),
            unresolved_bootstraps: 2
        }
    );
    assert!(!evidence.same_symbols());
    assert!(
        !cmp.indices_only(&before[5..], &after[5..])
            .unwrap()
            .same_symbols()
    );
    assert!(
        cmp.indices_only(&before[..2], &after[..2])
            .unwrap()
            .same_symbols()
    );
    Ok(())
}

#[test]
fn compare_every_other_byte_and_preserve_constant_types() -> Result<()> {
    let bytes = [
        0, 9, 1, 0, 1, b'A', 7, 0, 1, 7, 0, 1, 12, 0, 1, 0, 1, 11, 0, 2, 0, 4, 11, 0, 3, 0, 4, 3,
        0, 0, 0, 0, 4, 0, 0, 0, 0,
    ];
    let pool = Pool::read(&mut Reader::new(&bytes))?;
    let cmp = PoolComparison::new(&pool, &pool);
    let integer_float = cmp.indices_only(&[0x12, 7], &[0x12, 8]).unwrap();
    assert_eq!(integer_float.changed_symbols, 1);
    let a = [0xb9, 0, 5, 1, 0, 0xc5, 0, 2, 1, 0x10, 1, 0x99, 0, 3, 0xb1];
    let b = [0xb9, 0, 6, 1, 0, 0xc5, 0, 3, 1, 0x10, 1, 0x99, 0, 3, 0xb1];
    let evidence = cmp.indices_only(&a, &b).unwrap();
    assert!(evidence.same_symbols());
    assert_eq!(evidence.changed_indices, 2);
    assert_eq!(cmp.indices_only(&a, &a), None);
    assert_eq!(cmp.indices_only(&a, &b[..14]), None);
    for i in [3, 8, 10, 12, 13, 14] {
        let mut altered = b;
        altered[i] = altered[i].wrapping_add(1);
        assert_eq!(cmp.indices_only(&a, &altered), None, "byte {i}");
    }
    Ok(())
}

#[test]
fn catch_table_tracks_type_range_and_slot_independently() -> Result<()> {
    use super::CatchChange;
    use super::fixtures::catching;
    let class = "java/lang/Exception";
    let before = catching(class, 14, 2);
    let report = |name: &str, slot, end| {
        bytecode_diff(Some(&before), Some(&catching(name, slot, end)), None)
    };
    let hidden = report("java/lang/RuntimeException", 14, 2)?;
    assert_eq!(hidden.evidence.summary.kind, JarKind::Unclassified);
    assert_eq!(hidden.evidence.summary.referenced_constant_methods, 1);
    let method = &hidden.evidence.methods[0];
    assert_eq!(method.kind, MethodKind::ReferencedConstant);
    assert!(!method.code_changes.instructions && !method.code_changes.exception_table);
    assert_eq!(
        method.code_changes.catch_change,
        Some(CatchChange::DifferentType)
    );
    assert!(
        hidden
            .base
            .unwrap()
            .contains("catch #14  java/lang/Exception")
    );
    assert!(
        hidden
            .head
            .unwrap()
            .contains("catch #14  java/lang/RuntimeException")
    );
    for (slot, end, change) in [
        (15, 2, CatchChange::Reindexed),
        (0, 2, CatchChange::DifferentType),
        (14, 3, CatchChange::Layout),
        (0, 3, CatchChange::Layout),
    ] {
        let diff = report(class, slot, end)?;
        let method = &diff.evidence.methods[0];
        assert_eq!(method.kind, MethodKind::Bytecode);
        assert!(method.code_changes.exception_table);
        assert_eq!(method.code_changes.catch_change, Some(change));
        if slot == 0 {
            assert!(diff.head.unwrap().contains("catch #0  any"));
        }
    }
    Ok(())
}
