use super::ChangedFiles;
use crate::domain::ContentFilter as Filter;
use crate::domain::DiffSide;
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
        if counts.equivalent == 0 && selection.is_none() {
            return;
        }
        let compact = ui.available_width() < 205.;
        let title = match selection {
            None if compact => "All content".to_owned(),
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
            ui.selectable_value(
                selection,
                Some(Filter::Other),
                format!("Other changes   {}", counts.other),
            )
            .on_hover_text("Hide files whose only changes are a generated banner or line endings");
            ui.separator();
            ui.selectable_value(
                selection,
                Some(Filter::Equivalent),
                format!("Banner / EOL only   {}", counts.equivalent),
            );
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
            "{title}\n{} files differ only in an SFM Java banner or line endings.\nFiltering leaves the original diff and review marks intact.",
            counts.equivalent
        ));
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
