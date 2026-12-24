//! Narrow labels keep their beginning and ending (including the extension).
use eframe::egui::FontId;
use eframe::egui::Ui;
use std::borrow::Cow;
#[cfg(test)]
use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;

pub(super) fn fit<'s>(ui: &Ui, text: &'s str, font: &FontId, available: f32) -> Cow<'s, str> {
    ui.fonts_mut(|fonts| middle(text, available, |c| fonts.glyph_width(font, c)))
}

fn middle(text: &str, width: f32, mut measure: impl FnMut(char) -> f32) -> Cow<'_, str> {
    if width <= 0. {
        return Cow::Borrowed("");
    }
    let mut remaining = width;
    for c in text.chars() {
        remaining -= measure(c);
        if remaining < 0. {
            break;
        }
    }
    if remaining >= 0. {
        return Cow::Borrowed(text);
    }
    let mut available = width - measure('…');
    if available < 0. {
        return Cow::Borrowed("");
    }
    let mut chars = text.char_indices();
    let (mut left, mut right) = (0, text.len());
    let mut from_start = true;
    loop {
        let next = if from_start {
            chars.next()
        } else {
            chars.next_back()
        };
        let Some((index, c)) = next else { break };
        available -= measure(c);
        if available < 0. {
            break;
        }
        if from_start {
            left = index + c.len_utf8();
        } else {
            right = index;
        }
        from_start = !from_start;
    }
    Cow::Owned(format!(
        "{}…{}",
        text[..left].trim_end_matches('.'),
        &text[right..]
    ))
}

#[test]
fn limits_never_split_utf8_and_preserve_a_visible_suffix() {
    for (width, expected) in [
        (0u16, ""),
        (1, "…"),
        (3, "λ…a"),
        (5, "λ🍒…va"),
        (7, "λ🍒.java"),
    ] {
        assert_eq!(middle("λ🍒.java", f32::from(width), |_| 1.), expected);
    }
}

pub(super) fn path<'s>(ui: &Ui, text: &'s str, font: &FontId, available: f32) -> Cow<'s, str> {
    ui.fonts_mut(|fonts| path_label(text, available, |c| fonts.glyph_width(font, c)))
}

fn path_label(text: &str, width: f32, mut measure: impl FnMut(char) -> f32) -> Cow<'_, str> {
    if width <= 0. {
        return Cow::Borrowed("");
    }
    // Prefer the full name, then the largest suffix of whole components.
    let mut remaining = width;
    let marker = measure('…') + measure('/');
    let mut start = None;
    for (i, c) in text.char_indices().rev() {
        if c == '/' && remaining >= marker {
            start = Some(i + 1);
        }
        remaining -= measure(c);
        if remaining < 0. {
            break;
        }
    }
    if remaining >= 0. {
        return Cow::Borrowed(text);
    }
    if let Some(offset) = start {
        return Cow::Owned(format!("…/{}", &text[offset..]));
    }
    let name = text.rsplit('/').next().unwrap_or(text);
    // Reserve the extension separately so a repeated suffix such as
    // .class still leaves room for a distinguishing nested class name.
    if let Some((stem, ext)) = name.rsplit_once('.')
        && !stem.is_empty()
        && !ext.is_empty()
        && ext.len() <= 10
    {
        let left = width - measure('.') - ext.chars().map(&mut measure).sum::<f32>();
        let keep_ext = left >= measure('…') + 4. * measure('a');
        if ext == "class"
            && let Some(split) = stem.rfind('$')
            && split > 0
            && stem[split + 1..].chars().any(char::is_alphabetic)
        {
            // When several members start with the same long owner, preserve
            // the nested name. Anonymous classes already have a short suffix.
            let (owner, member) = stem.split_at(split);
            let room = if keep_ext { left } else { width };
            let extra = room - member.chars().map(&mut measure).sum::<f32>();
            let extension = if keep_ext { ".class" } else { "" };
            return if extra >= measure('…') {
                Cow::Owned(format!(
                    "{}{member}{extension}",
                    middle(owner, extra, measure)
                ))
            } else {
                Cow::Owned(format!("{}{extension}", middle(member, room, measure)))
            };
        }
        if keep_ext {
            return Cow::Owned(format!("{}.{ext}", middle(stem, left, measure)));
        }
        if ext == "class" {
            return middle(stem, width, measure);
        }
    }
    middle(name, width, measure)
}

#[test]
fn compact_file_names_keep_nested_classes_distinct() {
    let label = |name, width: u16| path_label(name, f32::from(width), |_| 1.).into_owned();
    let names = [
        "SFMConfigReadWriter$1.class",
        "SFMConfigReadWriter$ConfigSyncResult.class",
        "SFMConfigReadWriter.class",
    ];
    let narrow = names.map(|name| label(name, 8));
    assert_eq!(narrow, ["SFMC…r$1", "$Con…ult", "SFMC…ter"]);
    let [inner, nested, outer] = names.map(|name| label(name, 14));
    assert_eq!(inner, "SFMC…r$1.class");
    assert_eq!(nested, "$Con…ult.class");
    assert_eq!(outer, "SFMC…ter.class");
    assert_eq!(label("src/main/java/Widget.java", 18), "…/java/Widget.java");
    assert_eq!(label("src/main/java/Widget.java", 11), "Widget.java");
    assert_eq!(label("src/αβγδ.md", 5), "αβ…md");
    assert_eq!(label(".gitignore", 5), ".g…re");
    assert_eq!(label("folder/file.rs", 0), "");
}

/// Takes the sorted file names in one directory.
/// Leave full names and already distinct compact names alone. For aliases
/// like Client…Screen.java, prefer the words which differ between siblings.
#[cfg(test)]
pub(super) fn siblings(
    names: &[&str],
    width: f32,
    mut measure: impl FnMut(char) -> f32,
) -> Vec<String> {
    let mut labels = Vec::with_capacity(names.len());
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, &name) in names.iter().enumerate() {
        let label = path_label(name, width, &mut measure).into_owned();
        groups.entry(label.clone()).or_default().push(i);
        labels.push(label);
    }
    let mut used: BTreeSet<String> = groups.keys().cloned().collect();
    for group in groups.values().filter(|rows| rows.len() > 1) {
        let first = names[group[0]];
        let prefix = group
            .iter()
            .map(|&i| common_start(first, names[i]))
            .min()
            .unwrap_or(0);
        let suffix = group
            .iter()
            .map(|&i| common_end(first, names[i]))
            .min()
            .unwrap_or(0);
        for (n, &i) in group.iter().enumerate() {
            let name = names[i];
            if labels[i] == name {
                continue;
            }
            let before = n.checked_sub(1).and_then(|j| group.get(j));
            let after = group.get(n + 1);
            let pivot = before
                .into_iter()
                .chain(after)
                .map(|&j| common_start(name, names[j]))
                .max()
                .unwrap_or(prefix);
            if let Some(label) = distinct(name, prefix, suffix, pivot, width, &mut measure, &used) {
                used.insert(label.clone());
                labels[i] = label;
            }
        }
    }
    labels
}

#[cfg(test)]
fn common_start(a: &str, b: &str) -> usize {
    a.chars()
        .zip(b.chars())
        .take_while(|(x, y)| x == y)
        .map(|(c, _)| c.len_utf8())
        .sum()
}

#[cfg(test)]
fn common_end(a: &str, b: &str) -> usize {
    a.chars()
        .rev()
        .zip(b.chars().rev())
        .take_while(|(x, y)| x == y)
        .map(|(c, _)| c.len_utf8())
        .sum()
}

#[cfg(test)]
fn distinct(
    name: &str,
    prefix: usize,
    suffix: usize,
    pivot: usize,
    width: f32,
    measure: &mut impl FnMut(char) -> f32,
    used: &BTreeSet<String>,
) -> Option<String> {
    let dots = measure('…');
    let mut starts = Vec::new();
    let mut xs = Vec::new();
    let mut previous = None;
    let mut advance = 0.;
    let mut chars = name.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if word_break(previous, c, chars.peek().map(|&(_, ch)| ch)) {
            starts.push(xs.len());
        }
        xs.push((at, advance));
        previous = Some(c);
        advance += measure(c);
    }
    let last = xs.len().checked_sub(1)?;
    xs.push((name.len(), advance));
    starts.push(xs.len() - 1);
    let mut at = xs.partition_point(|&(offset, _)| offset < pivot).min(last);
    // When one stem is a prefix of another, the first difference can
    // be the dot before the extension. Show the preceding word instead.
    if at > 0 && name[xs[at].0..].starts_with('.') {
        at = starts
            .iter()
            .copied()
            .take_while(|&i| i < at)
            .last()
            .unwrap_or(0);
    }
    let lo = starts
        .iter()
        .copied()
        .take_while(|&i| xs[i].0 <= prefix)
        .last()
        .unwrap_or(0);
    let hi = starts
        .iter()
        .copied()
        .find(|&i| xs[i].0 >= name.len() - suffix)
        .unwrap_or(xs.len() - 1);
    let fits = |i: usize, j: usize| {
        let cost = xs[j].1 - xs[i].1
            + if i > 0 { dots } else { 0. }
            + if j < xs.len() - 1 { dots } else { 0. };
        cost <= width
    };
    let label = |i: usize, j: usize| {
        let text = &name[xs[i].0..xs[j].0];
        if (i > 0 && text.starts_with(['.', '-', '_']))
            || (j < xs.len() - 1 && text.ends_with(['.', '-', '_']))
            || !text.chars().any(char::is_alphanumeric)
        {
            return None;
        }
        let head = if i == 0 { "" } else { "…" };
        let tail = if j == xs.len() - 1 { "" } else { "…" };
        let value = format!("{head}{text}{tail}");
        (!used.contains(&value)).then_some(value)
    };
    if lo < hi
        && hi - lo >= 3
        && fits(lo, hi)
        && let Some(text) = label(lo, hi)
    {
        return Some(text);
    }
    excerpt(&starts, at, xs.len() - 1, fits, label)
}

#[cfg(test)]
fn excerpt(
    starts: &[usize],
    at: usize,
    end: usize,
    fits: impl Fn(usize, usize) -> bool,
    label: impl Fn(usize, usize) -> Option<String>,
) -> Option<String> {
    const CONTEXT: usize = 64;
    // Prefer complete words around the first letter that distinguishes
    // this name from its closest alphabetical neighbors.
    let split = starts.partition_point(|&i| i <= at);
    let mut best = None;
    // A Git tree may contain arbitrary runs of zero-width characters.
    // Bound the candidate search even when glyph widths do not advance.
    for &i in starts[..split].iter().rev().take(CONTEXT) {
        if !fits(i, at + 1) {
            break;
        }
        for &j in starts[split..].iter().take(CONTEXT) {
            if !fits(i, j) {
                break;
            }
            let score = j - i;
            if score >= 3
                && best.as_ref().is_none_or(|(n, _)| score > *n)
                && let Some(text) = label(i, j)
            {
                best = Some((score, text));
            }
        }
    }
    if let Some((_, text)) = best {
        return Some(text);
    }
    // A single long word can exceed the entire pane.
    for i in (0..=at).rev().take(CONTEXT) {
        if !fits(i, at + 1) {
            break;
        }
        let mut j = at + 1;
        while j < end && j - i < CONTEXT && fits(i, j + 1) {
            j += 1;
        }
        if let Some(text) = label(i, j) {
            return Some(text);
        }
        if j > at + 1
            && fits(i, j - 1)
            && let Some(text) = label(i, j - 1)
        {
            return Some(text);
        }
    }
    None
}

#[cfg(test)]
fn word_break(previous: Option<char>, c: char, next: Option<char>) -> bool {
    let Some(p) = previous else { return true };
    !p.is_alphanumeric()
        || !c.is_alphanumeric()
        || p.is_numeric() != c.is_numeric()
        || (c.is_uppercase() && (p.is_lowercase() || next.is_some_and(char::is_lowercase)))
}

#[test]
fn replace_only_ambiguous_sibling_captions() {
    let names = [
        "ClientManagerScreen.java",
        "ClientProgramSigningScreen.java",
        "ClientSigningKeysScreen.java",
        "LargeReleaseNotes.md",
        "Menu.java",
    ];
    let labels = siblings(&names, 18., |_| 1.);
    assert_eq!(
        &labels[..3],
        &["…Manager…", "…ProgramSigning…", "…SigningKeys…"]
    );
    for i in [3, 4] {
        assert_eq!(labels[i], path_label(names[i], 18., |_| 1.));
    }
}

#[test]
fn narrow_siblings_are_bounded_and_keep_distinguishing_text() {
    let names = [
        "ReleaseReview001Test.java",
        "ReleaseReview002Test.java",
        "ReleaseReview003Test.java",
        "ReleaseReviewΔιαφοράTest.java",
        "ReleaseReviewΕλλάδαTest.java",
    ];
    for width in 0..=32u16 {
        let labels = siblings(&names, f32::from(width), |_| 1.);
        for label in &labels {
            assert!(label.chars().count() <= usize::from(width), "{label}");
        }
        if width >= 8 {
            assert_eq!(
                labels.iter().collect::<BTreeSet<_>>().len(),
                names.len(),
                "{width} {labels:?}"
            );
        }
    }
}

#[test]
fn no_bare_extension_when_one_stem_is_a_prefix_of_another() {
    let names = [
        "SFMSelectorRepository.java",
        "SFMSelectorRepositoryEntry.java",
        "SFMSelectorRepositorySnapshot.java",
        "SFMSelectorRevision.java",
    ];
    for width in 9..=21u16 {
        let labels = siblings(&names, f32::from(width), |_| 1.);
        for label in &labels {
            assert!(
                !label.starts_with("….") && !label.ends_with(".…"),
                "{width} {labels:?}"
            );
        }
        assert_eq!(
            labels.iter().collect::<BTreeSet<_>>().len(),
            names.len(),
            "{width} {labels:?}"
        );
    }
}
