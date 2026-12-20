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
