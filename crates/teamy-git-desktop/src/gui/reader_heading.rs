use super::ReviewLabel;
use super::compact_name;
use super::comparison_names::ComparisonNames;
use super::theme;
use crate::domain::ReviewSource;
use crate::domain::SessionId;
use eframe::egui::Color32;
use eframe::egui::FontId;
use eframe::egui::Label;
use eframe::egui::TextFormat;
use eframe::egui::Ui;
use eframe::egui::text::LayoutJob;

fn width(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.fonts_mut(|fonts| {
        text.chars()
            .map(|c| fonts.glyph_width(font, c))
            .sum::<f32>()
            .ceil()
    })
}

fn append(job: &mut LayoutJob, text: &str, font: &FontId, color: Color32) {
    job.append(text, 0., TextFormat::simple(font.clone(), color));
}

#[expect(
    dead_code,
    reason = "Retained compact heading layout while PortalShell renders the resource header"
)]
pub(super) fn show(ui: &mut Ui, id: &SessionId, source: &ReviewSource) {
    let space = ui.available_width() - 4.;
    if space < 10. {
        return;
    }
    let (job, tip) = if let Some(jars) = &source.jars {
        let (base, head) = jars.names();
        let mut names = if base == head {
            ComparisonNames::paths(&jars.base, &jars.head)
        } else {
            ComparisonNames {
                base: base.into(),
                head: head.into(),
                target: String::new(),
            }
        };
        if let Some(target) = &jars.target {
            names.target.clone_from(target);
        }
        (pair(ui, space, &names), ReviewLabel::jar_tip(jars))
    } else if let Some(folders) = &source.folders {
        let names = if let Some(pin) = &folders.base_git {
            ComparisonNames {
                base: pin.revision.clone(),
                head: ReviewLabel::new(id, source).title,
                target: String::new(),
            }
        } else {
            ComparisonNames::paths(&folders.base, &folders.head)
        };
        (pair(ui, space, &names), ReviewLabel::folder_tip(folders))
    } else {
        let name = source.repository_name();
        let tip = source
            .pr_number
            .map_or_else(|| name.clone(), |number| format!("{name}  #{number}"));
        (repository(ui, space, &name, source.pr_number), tip)
    };
    ui.add(Label::new(job).truncate()).on_hover_text(tip);
}

fn repository(ui: &Ui, space: f32, name: &str, pr: Option<u64>) -> LayoutJob {
    let palette = theme::palette(ui);
    let mut job = LayoutJob::default();
    let mut font = FontId::new(17., theme::heading_family());
    let number = pr.map_or_else(String::new, |n| format!("  #{n}"));
    let mut repo = name;
    if width(ui, repo, &font) + width(ui, &number, &font) > space {
        repo = name.rsplit('/').next().unwrap_or(name);
        font.size = 15.;
    }
    let available = space - width(ui, &number, &font);
    let short = compact_name::fit(ui, repo, &font, available);
    append(&mut job, &short, &font, palette.text_color());
    append(
        &mut job,
        if short.is_empty() {
            number.trim()
        } else {
            &number
        },
        &font,
        palette.accent_color(),
    );
    job
}

fn pair(ui: &Ui, space: f32, names: &ComparisonNames) -> LayoutJob {
    let palette = theme::palette(ui);
    let mut job = LayoutJob::default();
    let mut font = FontId::new(17., theme::heading_family());
    let mut arrow = "  →  ";
    let mut base = width(ui, &names.base, &font);
    let mut head = width(ui, &names.head, &font);
    if base + head + width(ui, arrow, &font) > space {
        arrow = " → ";
        font.size = 15.;
        base = width(ui, &names.base, &font);
        head = width(ui, &names.head, &font);
    }
    let budget = space - width(ui, arrow, &font);
    // Give both sides equal space first. A shorter name yields the rest.
    let left = base.min((budget * 0.5).max(budget - head));
    let right = budget - left;
    append(
        &mut job,
        &compact_name::fit(ui, &names.base, &font, left),
        &font,
        palette.text_color(),
    );
    append(&mut job, arrow, &font, palette.accent_color());
    append(
        &mut job,
        &compact_name::fit(ui, &names.head, &font, right),
        &font,
        palette.text_color(),
    );
    let detail = FontId::proportional(14.);
    let rest = budget - base - head - width(ui, "    ·    ", &detail);
    if !names.target.is_empty() && rest >= 58. {
        let mut label = names.target.as_str();
        if let Some((first, _)) = label.split_once('/')
            && width(ui, label, &detail) > rest
        {
            label = first;
        }
        let target = compact_name::fit(ui, label, &detail, rest);
        append(&mut job, "    ·    ", &detail, palette.muted_color());
        append(&mut job, &target, &detail, palette.muted_color());
    }
    job
}

#[test]
fn compact_headers_keep_pull_number_and_both_folder_versions_readable() {
    use eframe::egui::Context;
    use eframe::egui::RawInput;
    let ctx = Context::default();
    theme::configure(&ctx);
    let names = ComparisonNames::paths(
        "p/sfm-4.35.0/mc-1.19.2/src/main/resources/programs",
        "p/sfm-dev/mc-1.19.2/src/main/resources/programs",
    );
    ctx.run_ui(RawInput::default(), |ui| {
        let pr = repository(ui, 126., "TeamDman/teamy-docs", Some(4));
        assert_eq!(pr.text, "teamy-docs  #4");
        assert!(
            repository(ui, 45., "owner/project", Some(101))
                .text
                .ends_with("#101")
        );
        let compact = pair(ui, 302., &names);
        assert!(
            compact.text.contains("sfm-4.35.0  →  sfm-dev"),
            "{}",
            compact.text
        );
        assert!(compact.text.ends_with("mc-1.19.2"), "{}", compact.text);
        let full = pair(ui, 620., &names);
        assert!(full.text.ends_with("mc-1.19.2/…/programs"), "{}", full.text);
    })
    .textures_delta
    .clear();
}
