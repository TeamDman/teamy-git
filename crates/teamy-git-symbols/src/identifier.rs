#[must_use]
pub fn identifier_part(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$' | '#')
}

/// egui positions a caret between Unicode scalar values, including just after a name.
#[must_use]
pub fn symbol_at(text: &str, character: usize) -> Option<String> {
    let byte = text
        .char_indices()
        .nth(character)
        .map_or(text.len(), |(i, _)| i);
    let (prefix, suffix) = text.split_at(byte);
    let start = prefix.trim_end_matches(identifier_part).len();
    let end = suffix
        .find(|c| !identifier_part(c))
        .map_or(text.len(), |i| byte + i);
    (start < end).then(|| text[start..end].to_owned())
}

#[test]
fn symbol_near_a_unicode_caret() {
    assert_eq!(symbol_at("a.ƒoo(π)", 3).as_deref(), Some("ƒoo"));
    assert_eq!(symbol_at("a.ƒoo(π)", 5).as_deref(), Some("ƒoo"));
    assert_eq!(symbol_at("a.ƒoo(π)", 6).as_deref(), Some("π"));
    assert_eq!(symbol_at("→ $value_2", 5).as_deref(), Some("$value_2"));
    assert_eq!(symbol_at("a  b", 2), None);
    assert_eq!(symbol_at("a  b", 4).as_deref(), Some("b"));
    assert_eq!(symbol_at("", 0), None);
}

#[must_use]
pub fn has_name(text: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    text.match_indices(name).any(|(i, _)| {
        !text[..i].chars().next_back().is_some_and(identifier_part)
            && !text[i + name.len()..]
                .chars()
                .next()
                .is_some_and(identifier_part)
    })
}

#[test]
fn only_a_whole_identifier_on_the_requested_line_is_eligible() {
    assert!(has_name("π.test(1)", "test"));
    assert!(has_name("doTest($myValue)", "$myValue"));
    assert!(!has_name("non_test(1)", "test"));
    assert!(!has_name("testing(1)", "test"));
    assert!(!has_name("πtest(1)", "test"));
    assert!(!has_name("raise($myValue)", "myValue"));
}
