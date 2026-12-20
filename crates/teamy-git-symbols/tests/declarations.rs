use teamy_git_symbols::Declaration;
use teamy_git_symbols::DeclarationKind as Kind;
use teamy_git_symbols::SourceLanguage as Language;

fn declarations(language: Language, source: &str) -> Vec<Declaration> {
    let rows = language.declarations(source, None).unwrap();
    for d in &rows {
        assert_eq!(source.get(d.byte_start..d.byte_end), Some(d.name.as_str()));
        let start = &source[..d.byte_start];
        let prefix = start.rsplit('\n').next().unwrap();
        assert_eq!(d.line, start.split('\n').count());
        let exact = language.declarations(source, Some(&d.name)).unwrap();
        let expected: Vec<_> = rows
            .iter()
            .filter(|decl| decl.name == d.name)
            .cloned()
            .collect();
        assert_eq!(exact, expected, "{}", d.name);
        assert_eq!(d.column, prefix.chars().count() + 1);
    }
    rows
}

fn names(rows: &[Declaration]) -> Vec<(String, Kind)> {
    rows.iter().map(|d| (d.qualified_name(), d.kind)).collect()
}

#[test]
fn java_matches_declarations_excluding_calls_strings_and_comments() {
    let source = "class Motor {\r\n  int count, limit;\r\n  Motor() {}\r\n  /* void run() */ String s = \"run\";\r\n  void run() { run(42); int run = 1; }\r\n  void run(int n) {}\r\n}";
    let all = declarations(Language::Java, source);
    assert_eq!(
        names(&all),
        [
            ("Motor".into(), Kind::Class),
            ("Motor.count".into(), Kind::Field),
            ("Motor.limit".into(), Kind::Field),
            ("Motor.Motor".into(), Kind::Constructor),
            ("Motor.s".into(), Kind::Field),
            ("Motor.run".into(), Kind::Method),
            ("Motor.run".into(), Kind::Method),
        ]
    );
    let exact = Language::Java.declarations(source, Some("run")).unwrap();
    assert_eq!(exact, all[5..]);
    assert_eq!(
        Language::Java.declarations(source, Some("Run")).unwrap(),
        []
    );
    assert_eq!(exact[0].line, 5);
}

#[test]
fn nested_declarations_keep_unicode_byte_ranges_and_their_nearest_owner() {
    let source = "record Café(int n) { interface Inner { /* αβ */ int étape(); } }";
    let rows = declarations(Language::Java, source);
    assert_eq!(
        names(&rows),
        [
            ("Café".into(), Kind::Record),
            ("Café.Inner".into(), Kind::Interface),
            ("Inner.étape".into(), Kind::Method),
        ]
    );
    assert!(rows[2].column < rows[2].byte_start);
}

#[test]
fn rust_functions_methods_and_variants() {
    let source = "enum Kind { Green }\nstruct Item { value: u32 }\nimpl Item { fn run(&self) {} }\nfn run() {}";
    let rows = declarations(Language::Rust, source);
    assert_eq!(
        names(&rows),
        [
            ("Kind".into(), Kind::Enum),
            ("Kind.Green".into(), Kind::Variant),
            ("Item".into(), Kind::Struct),
            ("Item.value".into(), Kind::Field),
            ("Item.run".into(), Kind::Method),
            ("run".into(), Kind::Function),
        ]
    );
}

#[test]
fn javascript_and_typescript_skip_locals() {
    let js = "export const build = () => {}; function run() { const hidden = 2; build(); } class App { render() {} }";
    for language in [Language::JavaScript, Language::TypeScript] {
        let rows = declarations(language, js);
        assert_eq!(
            names(&rows),
            [
                ("build".into(), Kind::Function),
                ("run".into(), Kind::Function),
                ("App".into(), Kind::Class),
                ("App.render".into(), Kind::Method),
            ]
        );
    }
    let ts = "export interface Item { id: number; open(): void; } type Id = number;";
    assert_eq!(
        names(&declarations(Language::TypeScript, ts)),
        [
            ("Item".into(), Kind::Interface),
            ("Item.id".into(), Kind::Field),
            ("Item.open".into(), Kind::Method),
            ("Id".into(), Kind::Type),
        ]
    );
    assert_eq!(Language::for_extension("MTS"), Some(Language::TypeScript));
    assert!(!Language::Json.has_declarations());
}

#[test]
fn overload_labels_use_types_without_duplicating_constructors_or_showing_annotations() {
    let source = r#"class Motor {
  Motor() {}
  Motor(@Label("private") final List<String> values, int counts[]) {}
  void submit(/* docs */ String... args) {}
  void submit(long value, String[] names) {}
}"#;
    let list = declarations(Language::Java, source);
    assert_eq!(
        list.iter().map(Declaration::signature).collect::<Vec<_>>(),
        [
            "Motor",
            "Motor()",
            "Motor(List<String>, int[])",
            "Motor.submit(String...)",
            "Motor.submit(long, String[])"
        ]
    );
    assert_eq!(list[1].qualified_name(), "Motor.Motor");
}
