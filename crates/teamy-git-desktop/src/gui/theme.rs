//! Shared native palette bridge and sizing for Teamy Git views.
//!
//! Colors are resolved live from the active `cloud_terrastodon_ui_shell`
//! [`ShellThemeResource`] so Light, Dark, Auto, Teamy Slate, High Contrast,
//! and user-forked themes stay coherent across every window and split pane.
use cloud_terrastodon_ui_shell::portal_typography;
use cloud_terrastodon_ui_shell::shell_theme_palette::ShellThemePalette;
use cloud_terrastodon_ui_shell::shell_theme_resource::ShellThemeResource;
use eframe::egui::Align2;
use eframe::egui::Button;
use eframe::egui::Context;
#[cfg(windows)]
use eframe::egui::FontDefinitions;
use eframe::egui::FontFamily;
use eframe::egui::Id;
use eframe::egui::Label;
use eframe::egui::Modal;
use eframe::egui::Response;
use eframe::egui::RichText;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::path::Path;

/// Make room for the primary action when the native window is short.
pub(super) fn compact(ui: &Ui) -> bool {
    compact_viewport(ui.ctx())
}

pub(super) fn compact_viewport(ctx: &Context) -> bool {
    ctx.viewport_rect().height() < 560.
}

/// Active theme palette for widgets drawn inside `ui`.
pub(super) fn palette(ui: &Ui) -> ShellThemePalette {
    ShellThemeResource::active(ui).palette
}

/// Active theme palette for modals or helpers that only have an `egui::Context`.
pub(super) fn palette_from_ctx(ctx: &Context) -> ShellThemePalette {
    ShellThemeResource::active_from_ctx(ctx)
        .unwrap_or_else(|| {
            if ctx.global_style().visuals.dark_mode {
                ShellThemeResource::teamy_slate()
            } else {
                ShellThemeResource::azure_light()
            }
        })
        .palette
}

pub(super) fn configure(ctx: &Context) {
    let fallback_theme = ShellThemeResource::teamy_slate();
    let mut fonts = portal_typography::build_font_definitions_for(&fallback_theme.typography);
    #[cfg(windows)]
    install_heading_font(&mut fonts);
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts
        .families
        .entry(heading_family())
        .or_default()
        .extend(fallback);
    ctx.set_fonts(fonts);
    ShellThemeResource::install_active(ctx, fallback_theme.clone());
    ctx.global_style_mut(|style| {
        fallback_theme.typography.apply_to_style(style);
        let spacing = &mut style.spacing;
        spacing.item_spacing = vec2(8., 6.);
        spacing.button_padding = vec2(12., 6.);
        spacing.interact_size.y = 26.;
        style.visuals = fallback_theme.to_visuals();
    });
}

#[cfg(windows)]
fn install_heading_font(defs: &mut FontDefinitions) {
    use eframe::egui::FontData;
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use tracing::debug;
    let Some(windows) = env::var_os("WINDIR") else {
        return;
    };
    let path = PathBuf::from(windows).join("Fonts").join("seguisb.ttf");
    match fs::read(&path) {
        Ok(data) => {
            defs.font_data
                .insert("seguisb.ttf".into(), FontData::from_owned(data).into());
            defs.families
                .entry(heading_family())
                .or_default()
                .insert(0, "seguisb.ttf".into());
        }
        Err(error) => debug!(%error, "Using bundled fallback heading font"),
    }
}

pub(super) fn heading_family() -> FontFamily {
    FontFamily::Name("Heading".into())
}

pub(super) fn path_tail(ui: &mut Ui, raw: &str, depth: usize) {
    let link = palette(ui).link_color();
    let path = Path::new(raw);
    if path.has_root() && (path.parent().is_none() || path.components().count() <= depth) {
        ui.add(Label::new(secondary(raw).color(link)).truncate())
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
    ui.add(Label::new(secondary(parts.join("  /  ")).color(link)).truncate())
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
    RichText::new(text).size(size).family(heading_family())
}

pub(super) fn secondary(text: impl Into<String>) -> RichText {
    RichText::new(text).weak().size(14.)
}

pub(super) fn primary(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let p = palette(ui);
    ui.add_enabled(
        enabled,
        Button::new(title(text, 15.).color(p.accent_ink_color()))
            .fill(p.accent_color())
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

#[test]
fn configured_fonts_shape_shell_ui_symbols_without_missing_glyph_boxes() {
    use eframe::egui::Color32;
    use eframe::egui::FontId;
    use eframe::egui::RawInput;

    let ctx = Context::default();
    configure(&ctx);
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        for family in [
            FontFamily::Proportional,
            FontFamily::Monospace,
            heading_family(),
        ] {
            let font_id = FontId::new(14.0, family.clone());
            let replacement_uv = ui.fonts_mut(|fonts| {
                let galley =
                    fonts.layout_no_wrap("\u{E123}".to_owned(), font_id.clone(), Color32::WHITE);
                let glyph = &galley.rows[0].row.glyphs[0];
                (glyph.uv_rect.min, glyph.uv_rect.max)
            });
            let sample = "←→↑↓«»▼▶◀▲▾▸✓◆−·…╭╮╯╰─│";
            let galley = ui.fonts_mut(|fonts| {
                fonts.layout_no_wrap(sample.to_owned(), font_id.clone(), Color32::WHITE)
            });
            for placed_row in &galley.rows {
                for glyph in &placed_row.row.glyphs {
                    assert_ne!(
                        glyph.chr, '\u{FFFD}',
                        "symbol produced replacement char in {family:?}"
                    );
                    if cfg!(windows) {
                        assert_ne!(
                            (glyph.uv_rect.min, glyph.uv_rect.max),
                            replacement_uv,
                            "symbol {:?} (U+{:04X}) rendered missing-glyph box in {family:?}",
                            glyph.chr,
                            glyph.chr as u32
                        );
                    }
                }
            }
        }
    });
    output.textures_delta.clear();
}

#[test]
fn theme_font_updates_preserve_heading_family_and_theme_families() {
    use cloud_terrastodon_ui_shell::shell_theme_typography::ShellThemeTypography;
    use eframe::egui::RawInput;

    let ctx = Context::default();
    configure(&ctx);
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        let mut defs = ui.fonts_mut(|fonts| fonts.definitions().clone());
        let custom = ShellThemeTypography {
            proportional_font: Some("Allo Variable".to_owned()),
            heading_font: Some("Segoe UI Semibold".to_owned()),
            monospace_font: Some("Hack".to_owned()),
            ..ShellThemeTypography::default()
        };
        portal_typography::apply_theme_typography_to_definitions(&mut defs, &custom);
        assert!(
            defs.families.contains_key(&heading_family()),
            "custom Heading family must remain registered after theme font updates"
        );
        for family in [
            ShellThemeTypography::theme_proportional_family(),
            ShellThemeTypography::theme_heading_family(),
            ShellThemeTypography::theme_monospace_family(),
        ] {
            assert!(
                defs.families
                    .get(&family)
                    .is_some_and(|chain| !chain.is_empty()),
                "theme font family {family:?} must remain populated"
            );
        }
    });
    output.textures_delta.clear();
}
