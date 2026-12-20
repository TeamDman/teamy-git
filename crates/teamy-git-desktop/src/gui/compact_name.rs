//! Narrow labels keep their beginning and ending (including the extension).
use eframe::egui::FontId;
use eframe::egui::Ui;
use std::borrow::Cow;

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
