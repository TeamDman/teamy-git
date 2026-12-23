use super::ChangedFiles;
use super::ReviewWindowState;
use super::theme;
use crate::domain::ContentFilter as Filter;
use crate::domain::DiffSide;
use crate::domain::JavaFormatting;
use crate::domain::TextEquivalence;
use crate::operations::ContentCounts;
use eframe::egui::ComboBox;
use eframe::egui::Ui;

impl ChangedFiles {
    pub(super) fn content_choices(
        ui: &mut Ui,
        selection: &mut Option<Filter>,
        counts: ContentCounts,
    ) {
        if counts.equivalent == 0
            && counts.java_spacing == 0
            && counts.rust_formatting == 0
            && selection.is_none()
        {
            return;
        }
        let compact = ui.available_width() < 205.;
        let title = match selection {
            None if compact => "All content".to_owned(),
            None if counts.java_spacing + counts.rust_formatting > 0 => format!(
                "All   ·   {} formatting changes",
                counts.java_spacing + counts.rust_formatting + counts.equivalent
            ),
            Some(Filter::RustFormatting) => "Rust formatting".to_owned(),
            Some(Filter::JavaSpacing) => "Java spacing".to_owned(),
            Some(Filter::Unclassified) => "Unclassified".to_owned(),
            None if counts.banner == 0 => format!("All   ·   {} EOL only", counts.endings),
            None => format!("All   ·   {} banner / EOL only", counts.equivalent),
            Some(Filter::Other) => "Other changes".to_owned(),
            Some(Filter::Equivalent) if compact => "Banner / EOL".to_owned(),
            Some(Filter::Equivalent) => "Banner / EOL only".to_owned(),
            Some(Filter::Banner) => "With banner".to_owned(),
            Some(Filter::Endings) => "EOL only".to_owned(),
        };
        let menu = ComboBox::from_id_salt("content-filter")
            .selected_text(&title)
            .width(ui.available_width())
            .truncate();
        let choices = menu.show_ui(ui, |ui| {
            ui.selectable_value(selection, None, format!("All content   {}", counts.total));
            if counts.equivalent > 0 {
                ui.selectable_value(
                    selection,
                    Some(Filter::Other),
                    format!("Other changes   {}", counts.other),
                )
                .on_hover_text(
                    "Hide files whose only changes are a generated banner or line endings",
                );
            }
            if counts.java_spacing + counts.rust_formatting > 0 {
                let remaining = format!("Unclassified   {}", counts.unclassified);
                let choice = ui.selectable_value(selection, Some(Filter::Unclassified), remaining);
                choice.on_hover_text(
                    "Hide recognized formatting changes. Keep unclassified files.",
                );
            }
            ui.separator();
            if counts.rust_formatting > 0 {
                ui.selectable_value(selection, Some(Filter::RustFormatting), format!("Rust formatting   {}", counts.rust_formatting))
                    .on_hover_text("Matching Rust syntax with selected formatting transformations. Not a semantic proof.");
            }
            if counts.java_spacing > 0 {
                let spacing = format!("Java spacing   {}", counts.java_spacing);
                let choice = ui.selectable_value(selection, Some(Filter::JavaSpacing), spacing);
                choice
                    .on_hover_text("Same Java syntax and tokens. May also include an SFM banner.");
            }
            if counts.equivalent > 0 {
                let all = format!("Banner / EOL only   {}", counts.equivalent);
                ui.selectable_value(selection, Some(Filter::Equivalent), all);
            }
            if counts.banner > 0 {
                let banner = format!("With banner   {}", counts.banner);
                ui.selectable_value(selection, Some(Filter::Banner), banner)
                    .on_hover_text("Only a generated Java banner and possible line ending changes");
            }
            if counts.endings > 0 {
                let endings = format!("Line endings only   {}", counts.endings);
                ui.selectable_value(selection, Some(Filter::Endings), endings);
            }
        });
        choices.response.on_hover_text(format!(
            "{title}\nBanner or line endings only   {}\nJava spacing   {}\nRust formatting   {}\nFiltering leaves the original diff and review marks intact.",
            counts.equivalent, counts.java_spacing, counts.rust_formatting
        ));
    }

    pub(super) fn explain_hidden(ui: &mut Ui, state: &mut ReviewWindowState) -> bool {
        let counts = state.content_counts;
        if counts.total == 0
            || !matches!(
                state.file_filter.content,
                Some(Filter::Unclassified | Filter::Other)
            )
        {
            return false;
        }
        for (label, n) in [
            ("Banner / EOL", counts.equivalent),
            ("Java spacing", counts.java_spacing),
            ("Rust formatting", counts.rust_formatting),
        ] {
            if n > 0 {
                ui.label(theme::secondary(format!("{label}   {n}")).size(13.));
            }
        }
        if ui
            .button("Show all content")
            .on_hover_text("Keep the path, status and change filters")
            .clicked()
        {
            state.file_filter.content = None;
            state.rebuild_matches();
        }
        true
    }

    pub(super) fn spacing_hint(detail: JavaFormatting) -> String {
        let banner = match detail.banner_side {
            Some(DiffSide::Base) => "Generated Java banner removed\n",
            Some(DiffSide::Head) => "Generated Java banner added\n",
            None => "",
        };
        let gaps = detail.changed_gaps;
        let whitespace = if gaps == 1 {
            "1 whitespace gap changed".to_owned()
        } else {
            format!("{gaps} whitespace gaps changed")
        };
        let tokens = detail.tokens;
        let endings = match detail.multiline_endings {
            0 => String::new(),
            1 => "\n1 multiline token differs only in CRLF and LF".to_owned(),
            n => format!("\n{n} multiline tokens differ only in CRLF and LF"),
        };
        format!("{banner}Matching Java syntax   ·   {tokens} tokens\n{whitespace}{endings}")
    }

    pub(super) fn equivalence_hint(detail: TextEquivalence) -> String {
        let mut adjustments = Vec::with_capacity(3);
        if let Some(side) = detail.banner_side {
            adjustments.push(if side == DiffSide::Head {
                "Generated Java banner added"
            } else {
                "Generated Java banner removed"
            });
        }
        if detail.line_endings {
            adjustments.push("CRLF and LF line endings");
        }
        if detail.final_newline {
            adjustments.push("Final newline");
        }
        adjustments.push("All other bytes match");
        adjustments.join("\n")
    }
}
