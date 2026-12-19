use crate::domain::ChangeDifference as Difference;
use crate::operations::DifferenceCounts;
use eframe::egui::ComboBox;
use eframe::egui::Ui;

pub(super) fn label(reason: Difference) -> &'static str {
    match reason {
        Difference::New => "New",
        Difference::Diverged => "Diverged",
        Difference::Converged => "Converged",
        Difference::Both => "Both differ",
        Difference::Removed => "Removed",
        Difference::Kind => "Kind only",
    }
}

pub(super) fn hint(reason: Difference) -> &'static str {
    match reason {
        Difference::New => "Added with different contents or modes",
        Difference::Diverged => "The same existing file led to different results",
        Difference::Converged => "Different starting files led to the same result",
        Difference::Both => "The base entries differ and the head entries differ",
        Difference::Removed => "Different starting files were all removed",
        Difference::Kind => "Only the type of change differs",
    }
}

pub(super) fn show(ui: &mut Ui, selected: &mut Option<Difference>, counts: DifferenceCounts) {
    let current = selected.map_or("Any difference", label);
    ComboBox::from_id_salt("comparison-difference")
        .selected_text(current)
        .width(142.)
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, None, "Any difference");
            for (reason, total) in [
                (Difference::Diverged, counts.diverged),
                (Difference::New, counts.new),
                (Difference::Both, counts.both),
                (Difference::Converged, counts.converged),
                (Difference::Removed, counts.removed),
                (Difference::Kind, counts.kind),
            ] {
                if total > 0 || *selected == Some(reason) {
                    ui.selectable_value(
                        selected,
                        Some(reason),
                        format!("{}   {total}", label(reason)),
                    )
                    .on_hover_text(hint(reason));
                }
            }
        })
        .response
        .on_hover_text(selected.map_or(
            "Compare the starting and resulting files across reviews that changed this path",
            hint,
        ));
}
