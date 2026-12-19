use super::*;

fn key(name: &str, descriptor: &str) -> MethodKey {
    MethodKey {
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

fn token(line: usize, column: usize, width: usize, key: &MethodKey) -> MethodToken {
    MethodToken {
        name: key.name.clone(),
        descriptor: key.descriptor.clone(),
        line,
        column,
        end_column: column + width,
    }
}

#[test]
fn distinct_overloads_and_constructors_use_declaration_spans() {
    let text = "class Demo {\n   Demo() {}\n   @Deprecated\n   int value(int n) {\n      return n+1;\n   }\n   int value() { return 42; }\n}\n";
    let ctr = key("<init>", "()V");
    let plain = key("value", "()I");
    let changed = key("value", "(I)I");
    let file = JavaMethodMap::new(JavaFile {
        text: text.into(),
        methods: vec![
            token(2, 4, 4, &ctr),
            token(4, 8, 5, &changed),
            token(7, 8, 5, &plain),
        ],
    });
    assert_eq!(file.method(&ctr), Some(LineRange::new(2, 2).unwrap()));
    let range = file.method(&changed).unwrap();
    assert_eq!(range, LineRange::new(3, 6).unwrap());
    assert_eq!(
        file.slice(range),
        Some("   @Deprecated\n   int value(int n) {\n      return n+1;\n   }\n")
    );
    assert_eq!(file.method(&plain), Some(LineRange::new(7, 7).unwrap()));
}

#[test]
fn utf16_positions_skip_surrogate_interiors_and_respect_line_limits() {
    let offsets = Utf16Offsets::new("π😊a\n日\n");
    for (row, column, expected) in [
        (1, 1, Some(0)),
        (1, 2, Some(2)),
        (1, 3, None),
        (1, 4, Some(6)),
        (1, 6, None),
        (2, 1, Some(8)),
        (2, 2, Some(11)),
        (usize::MAX, 2, None),
        (2, usize::MAX, None),
    ] {
        assert_eq!(offsets.byte(row, column), expected);
    }
    let method = key("跑", "()I");
    let text = "class Demo {\n   @Name(\"😀\") int 跑() { return 3; }\n}\n";
    let file = JavaMethodMap::new(JavaFile {
        text: text.into(),
        methods: vec![token(2, 20, 1, &method)],
    });
    assert_eq!(file.method(&method), Some(LineRange::new(2, 2).unwrap()));
}

#[test]
fn ambiguous_declarations_calls_and_mismatched_names_have_no_range() {
    let text = "class A {\n  void act() { act(); }\n}\n";
    let desc = key("act", "()V");
    let real = token(2, 8, 3, &desc);
    for candidates in [
        vec![real.clone(), real],
        vec![token(2, 16, 3, &desc)],
        vec![token(2, 8, 3, &key("bad", "()V"))],
        vec![token(2, 8, 1, &desc)],
        vec![token(2, 999, 3, &desc)],
    ] {
        let map = JavaMethodMap::new(JavaFile {
            text: text.into(),
            methods: candidates,
        });
        assert_eq!(map.ranges.len(), 0);
    }
}

#[test]
fn a_bad_import_keeps_valid_methods_and_a_bad_body_falls_back() {
    let text = "import test.X.1;\nclass A {\n  int good() { return 1; }\n  int broken() { return ); }\n}\n";
    let good = key("good", "()I");
    let broken = key("broken", "()I");
    let map = JavaMethodMap::new(JavaFile {
        text: text.into(),
        methods: vec![token(3, 7, 4, &good), token(4, 7, 6, &broken)],
    });
    assert!(map.syntax_errors);
    assert!(map.method(&good).is_some());
    assert!(map.method(&broken).is_none());
}
