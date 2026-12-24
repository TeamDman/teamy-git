use super::ReviewBody;
use super::theme;
use crate::document::DocumentContentState;
use crate::domain::GitFileMode;
use crate::domain::NonAnchorableReason;
use crate::operations::ChangedFileReport;
use eframe::egui::Label;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;

impl ReviewBody<'_> {
    pub(super) fn details(
        ui: &mut Ui,
        file: &ChangedFileReport,
        content: &DocumentContentState,
        diff: bool,
    ) {
        if let Some(previous) = &file.old_path {
            ui.add(Label::new(theme::secondary(format!("Renamed from {previous}"))).truncate())
                .on_hover_text(previous.as_str());
        }
        if let (Some(before), Some(after)) = (file.base_mode, file.head_mode)
            && before != after
        {
            ui.colored_label(
                theme::palette(ui).accent_color(),
                format!("{}   →   {}", before.description(), after.description()),
            );
        }
        if diff {
            if file.base_mode == Some(GitFileMode::Symlink) && file.head_mode.is_none() {
                ui.label(theme::secondary("Symbolic link target"));
            }
            return;
        }
        let DocumentContentState::NonAnchorable { reason, byte_len } = content else {
            return;
        };
        let mode = file.head_mode.or(file.base_mode);
        let heading = match (reason, mode) {
            (_, Some(GitFileMode::Submodule)) => "Submodule",
            (_, Some(GitFileMode::Symlink)) => "Symbolic link",
            (NonAnchorableReason::GeneratedEvidence, _) => "Generated evidence",
            (NonAnchorableReason::InvalidUtf8, _) => "Invalid UTF-8",
            (NonAnchorableReason::BinaryContent, _) => "Binary content",
            (NonAnchorableReason::DeletedOnHead, _) => "Deleted on head",
            (NonAnchorableReason::UnsupportedFileType, _) => "Unsupported file type",
        };
        ScrollArea::vertical().show(ui, |ui| {
            ui.label(theme::title(heading, 22.));
            let detail = match (reason, mode) {
                (NonAnchorableReason::DeletedOnHead, _) => "Removed in this comparison".to_owned(),
                (_, Some(GitFileMode::Submodule)) => "Submodule commits".to_owned(),
                (_, Some(GitFileMode::Symlink)) => {
                    "Teamy Git leaves the link target unopened.".to_owned()
                }
                _ => format!("{byte_len} bytes on head"),
            };
            ui.label(theme::secondary(format!(
                "{detail}   ·   Comments unavailable"
            )));
            for (side, id, kind) in [
                ("Base", &file.base_blob_id, file.base_mode),
                ("Head", &file.head_blob_id, file.head_mode),
            ] {
                if let (Some(id), Some(kind)) = (id, kind) {
                    ui.add_space(12.);
                    ui.label(theme::secondary(format!(
                        "{side}   ·   {}",
                        kind.description()
                    )));
                    ui.monospace(id.as_str());
                }
            }
        });
    }
}
