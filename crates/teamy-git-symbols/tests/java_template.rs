use std::fmt::Write;
use teamy_git_symbols::DeclarationKind as Kind;
use teamy_git_symbols::JavaTemplate;

#[test]
fn nested_alternatives_keep_unique_ranges_in_the_original_template() {
    let source = r#"{% project_file_if targets.test %}
{% if features.screen %}
{% if targets.old %}
class Panel extends LegacyPanel {
{% elsif targets.next %}
class Panel extends NewPanel {
{% else %}
class Panel extends Screen {
{% endif %}
{% else %}
class Panel {
{% endif %}
    // méthode
{% case platform %}
{% when "a" %}
    void drawA() {}
{% when "b" %}
    void drawB() {}
{% else %}
    void drawC() {}
{% endcase %}
    {% if features.editor %}
    void openDetails() {}
    {% endif %}
    String étiquette = "openDetails";
    /* 💬 */ void shared() { openDetails(); }
}
"#
    .replace('\n', "\r\n");
    let plan = JavaTemplate::scan("Panel.java", &source).unwrap();
    let rows = plan.declarations(None).unwrap();
    let headers = plan.declarations(Some("Panel")).unwrap();
    assert_eq!(headers.len(), 4);
    assert_eq!(
        headers
            .iter()
            .map(|d| d.template_branch.as_deref().unwrap())
            .collect::<Vec<_>>(),
        [
            "if features.screen › if targets.old",
            "if features.screen › elsif targets.next",
            "if features.screen › else",
            "else"
        ]
    );
    assert!(headers.iter().all(|item| item.kind == Kind::Class));
    assert_eq!(
        headers.iter().map(|d| d.line).collect::<Vec<_>>(),
        [4, 6, 8, 11]
    );
    let names: Vec<_> = rows.iter().skip(4).map(|item| item.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "drawA",
            "drawB",
            "drawC",
            "openDetails",
            "étiquette",
            "shared"
        ]
    );
    for item in &rows {
        assert_eq!(&source[item.byte_start..item.byte_end], item.name);
        let line = &source[..item.byte_start];
        assert_eq!(line.matches('\n').count() + 1, item.line);
        assert_eq!(
            line.rsplit('\n').next().unwrap().chars().count() + 1,
            item.column
        );
        let exact = plan.declarations(Some(&item.name)).unwrap();
        assert!(exact.contains(item));
    }
    let call = plan.declarations(Some("openDetails")).unwrap();
    assert_eq!(call.len(), 1);
    assert_eq!(call[0].qualified_name(), "Panel.openDetails");
    assert_eq!(plan.declarations(Some("platform")).unwrap(), []);
}

#[test]
fn sibling_branches_share_passes_and_unrecognized_inputs_keep_their_text() {
    let mut source = String::from("class Handler {\n");
    for n in 0..32 {
        write!(
            source,
            "{{% if flag %}}\nvoid a{n}() {{}}\n{{% else %}}\nvoid b{n}() {{}}\n{{% endif %}}\n"
        )
        .unwrap();
    }
    source.push('}');
    let path = "module/core-liquid-template/src/Handler.java";
    let plan = JavaTemplate::scan(path, &source).unwrap();
    assert_eq!(plan.declarations(None).unwrap().len(), 65);
    assert!(JavaTemplate::scan("src/Handler.java", &source).is_none());
    let example =
        "class Example { String example = \"\"\"\n{% if x %}\n{% else %}\n{% endif %}\n\"\"\"; }";
    assert!(JavaTemplate::scan("src/Example.java", example).is_none());
    for invalid in [
        "{% unknown %}",
        "{% if a %}",
        "{% if a %}\n{% endcase %}",
        "{% if a %}\n{% else %}\n{% else %}\n{% endif %}",
        "{% when x %}\n",
        "{% else %}",
        "{% endif %}\n",
        "{% case c %}\n{% endcase %}",
        "{% if x %}class C {}{% endif %}",
    ] {
        assert!(JavaTemplate::scan(path, invalid).is_none(), "{invalid}");
    }
    let too_wide = format!(
        "{{% case c %}}\n{}{{% endcase %}}",
        "{% when 1 %}\n".repeat(17)
    );
    assert!(JavaTemplate::scan(path, &too_wide).is_none());
}

#[test]
fn different_signatures_at_one_source_location_are_not_combined() {
    let text =
        "class Demo {\nvoid draw(\n{% if a %}\nint x\n{% else %}\nlong x\n{% endif %}\n) {}\n}";
    let plan = JavaTemplate::scan("core-liquid-template/Demo.java", text).unwrap();
    let rows = plan.declarations(Some("draw")).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].parameters, None);
    assert_eq!(rows[0].template_branch, None);
}

#[test]
fn highlighting_preserves_offsets_and_all_alternatives_without_a_target() {
    let input = "\u{feff}{% project_file_if feature %}\r\n  {% if 漢字 %}\r\nclass A {}\r\n{% else %}\nclass Foo {}\n{% endif %}";
    let plan = JavaTemplate::scan("Screen.java", input).unwrap();
    let masked = plan.highlighting_input().unwrap();
    assert_eq!(masked.len(), input.len());
    assert_eq!(input.find("class A"), masked.find("class A"));
    assert_eq!(input.find("class Foo"), masked.find("class Foo"));
    for (left, right) in input.bytes().zip(masked.bytes()) {
        if matches!(left, b'\r' | b'\n') {
            assert_eq!(left, right);
        }
    }
    assert!(!masked.contains("{%"));
    let lines: Vec<_> = plan.directives().map(|(line, _)| line).collect();
    assert_eq!(lines, [0, 1, 3, 5]);
}
