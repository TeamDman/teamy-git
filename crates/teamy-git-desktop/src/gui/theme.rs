//! Shared native palette and sizing for the launcher and document reader.
use eframe::egui::Align2;
use eframe::egui::Button;
use eframe::egui::Color32;
use eframe::egui::Context;
use eframe::egui::FontDefinitions;
use eframe::egui::FontFamily;
use eframe::egui::FontId;
use eframe::egui::Id;
use eframe::egui::Label;
use eframe::egui::Modal;
use eframe::egui::Response;
use eframe::egui::RichText;
use eframe::egui::Stroke;
use eframe::egui::TextStyle;
use eframe::egui::Theme;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::path::Path;

pub(super) const CANVAS: Color32 = Color32::from_rgb(21, 26, 34);
pub(super) const RAIL: Color32 = Color32::from_rgb(15, 20, 27);
pub(super) const SURFACE: Color32 = Color32::from_rgb(30, 37, 48);
pub(super) const HOVER: Color32 = Color32::from_rgb(41, 52, 66);
pub(super) const LINE: Color32 = Color32::from_rgb(49, 61, 75);
pub(super) const OUTLINE: Color32 = Color32::from_rgb(74, 91, 110);
pub(super) const TEXT: Color32 = Color32::from_rgb(238, 243, 249);
pub(super) const MUTED: Color32 = Color32::from_rgb(163, 178, 197);
pub(super) const ACCENT: Color32 = Color32::from_rgb(86, 222, 188);
pub(super) const ADDED: Color32 = Color32::from_rgb(92, 212, 145);
pub(super) const ADDED_FILL: Color32 = Color32::from_rgb(25, 56, 47);
pub(super) const SELECTED: Color32 = Color32::from_rgb(24, 59, 59);
pub(super) const INK: Color32 = Color32::from_rgb(7, 37, 34);
pub(super) const WARNING: Color32 = Color32::from_rgb(255, 198, 111);
pub(super) const ERROR: Color32 = Color32::from_rgb(255, 148, 144);

/// Make room for the primary action when the native window is short.
pub(super) fn compact(ui: &Ui) -> bool {
    ui.ctx().viewport_rect().height() < 560.
}

pub(super) fn configure(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    let mut fonts = FontDefinitions::default();
    #[cfg(windows)]
    install_native_fonts(&mut fonts);
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts
        .families
        .entry(heading_family())
        .or_default()
        .extend(fallback);
    ctx.set_fonts(fonts);
    ctx.global_style_mut(|style| {
        for (role, size) in [
            (TextStyle::Body, 15.),
            (TextStyle::Small, 13.),
            (TextStyle::Button, 14.),
            (TextStyle::Heading, 21.),
        ] {
            style.text_styles.insert(role, FontId::proportional(size));
        }
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(14.));
        let spacing = &mut style.spacing;
        spacing.item_spacing = vec2(8., 6.);
        spacing.button_padding = vec2(12., 6.);
        spacing.interact_size.y = 26.;
        let v = &mut style.visuals;
        v.disabled_alpha = 0.7;
        v.panel_fill = CANVAS;
        v.window_fill = SURFACE;
        v.window_stroke = Stroke::new(1., LINE);
        v.window_corner_radius = 10.into();
        v.extreme_bg_color = RAIL;
        v.faint_bg_color = SURFACE;
        v.text_edit_bg_color = Some(RAIL);
        v.code_bg_color = SURFACE;
        v.warn_fg_color = WARNING;
        v.error_fg_color = ERROR;
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = Color32::from_rgb(37, 92, 120);
        v.selection.stroke = Stroke::new(1.5, ACCENT);
        let w = &mut v.widgets;
        for (widget, fill, edge) in [
            (&mut w.noninteractive, CANVAS, LINE),
            (&mut w.inactive, SURFACE, OUTLINE),
            (&mut w.hovered, HOVER, MUTED),
            (&mut w.active, SELECTED, ACCENT),
            (&mut w.open, SELECTED, ACCENT),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.fg_stroke = Stroke::new(1.3, TEXT);
            widget.bg_stroke = Stroke::new(1., edge);
            widget.corner_radius = 6.into();
            widget.expansion = 0.;
        }
    });
}

#[cfg(windows)]
fn install_native_fonts(defs: &mut FontDefinitions) {
    use eframe::egui::FontData;
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use tracing::debug;
    let Some(windows) = env::var_os("WINDIR") else {
        return;
    };
    let fonts = PathBuf::from(windows).join("Fonts");
    for (file, family) in [
        ("segoeui.ttf", FontFamily::Proportional),
        ("seguisb.ttf", heading_family()),
        ("consola.ttf", FontFamily::Monospace),
    ] {
        match fs::read(fonts.join(file)) {
            Ok(data) => {
                defs.font_data
                    .insert(file.into(), FontData::from_owned(data).into());
                defs.families
                    .entry(family)
                    .or_default()
                    .insert(0, file.into());
            }
            Err(error) => debug!(%error, file, "Using bundled fallback font"),
        }
    }
}

pub(super) fn heading_family() -> FontFamily {
    FontFamily::Name("Heading".into())
}

pub(super) fn path_tail(ui: &mut Ui, raw: &str, depth: usize) {
    let path = Path::new(raw);
    if path.has_root() && (path.parent().is_none() || path.components().count() <= depth) {
        ui.add(Label::new(secondary(raw).color(ACCENT)).truncate())
            .on_hover_text(raw);
        return;
    }
    let mut parts: Vec<_> = path
        .components()
        .rev()
        .take(depth)
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    parts.reverse();
    ui.add(Label::new(secondary(parts.join("  /  ")).color(ACCENT)).truncate())
        .on_hover_text(raw);
}

/// Preserve the file name and whole parent components in long repository paths.
pub(super) fn compact_repo_path(path: &str, limit: usize) -> String {
    if !path.contains('/') || path.chars().count() <= limit {
        return path.to_owned();
    }
    let mut count = 2;
    let mut start = path.len();
    for (offset, part) in path.rsplit('/').enumerate() {
        count += part.chars().count() + usize::from(offset != 0);
        if count > limit && offset > 0 {
            break;
        }
        start -= part.len() + usize::from(offset != 0);
    }
    format!("…/{}", &path[start..])
}

pub(super) fn title(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text)
        .size(size)
        .family(heading_family())
        .color(TEXT)
}

pub(super) fn secondary(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED).size(14.)
}

pub(super) fn primary(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    ui.add_enabled(
        enabled,
        Button::new(title(text, 15.).color(INK))
            .fill(ACCENT)
            .stroke(Stroke::NONE)
            .min_size(vec2(146., 40.)),
    )
}

pub(super) fn action(ui: &mut Ui, text: &str) -> Response {
    ui.add(Button::new(text).min_size(vec2(82., 38.)))
}

/// Render the dialog at full opacity immediately so CLI captures taken
/// just after opening it keep the underlying source out of the foreground.
pub(super) fn modal(name: &'static str) -> Modal {
    let id = Id::new(name);
    Modal::new(id).area(Modal::default_area(id).fade_in(false))
}

/// Anchor the query independently of the number of results. The list
/// below can shrink all the way down to a single empty-state message.
pub(super) fn picker_modal(ctx: &Context, name: &'static str) -> Modal {
    let offset = ((ctx.viewport_rect().height() - 594.) * 0.42).clamp(24., 105.);
    let mut picker = modal(name);
    picker.area = picker.area.anchor(Align2::CENTER_TOP, vec2(0., offset));
    picker
}

#[test]
fn short_repo_labels_keep_complete_path_components() {
    assert_eq!(compact_repo_path("src/é/小.java", 10), "…/é/小.java");
    assert_eq!(
        compact_repo_path("long/one/Widget.java", 8),
        "…/Widget.java"
    );
    assert_eq!(compact_repo_path("Widget.java", 4), "Widget.java");
    assert_eq!(compact_repo_path("a/b.rs", 6), "a/b.rs");
}
