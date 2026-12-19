use super::ChangedFiles;
use super::theme;
use crate::domain::JarChange;
use crate::domain::JarCounts;
use crate::domain::JarKind;
use eframe::egui::Color32;
use eframe::egui::ComboBox;
use eframe::egui::Ui;

const CATEGORIES: [JarKind; 8] = [
    JarKind::Bytecode,
    JarKind::Signature,
    JarKind::Unclassified,
    JarKind::LineNumbersOnly,
    JarKind::Resource,
    JarKind::ClassAdded,
    JarKind::ClassRemoved,
    JarKind::ArchiveMetadata,
];

pub(super) fn tint(kind: JarKind) -> Color32 {
    match kind {
        JarKind::Unclassified => theme::WARNING,
        JarKind::Bytecode | JarKind::Signature => theme::ACCENT,
        JarKind::ClassAdded => theme::ADDED,
        JarKind::ClassRemoved => theme::ERROR,
        JarKind::LineNumbersOnly => Color32::from_rgb(162, 182, 239),
        _ => theme::MUTED,
    }
}

pub(super) fn label(jar: &JarChange) -> &'static str {
    if jar.kind == JarKind::Unclassified && jar.referenced_constant_methods > 0 {
        "Constant ref."
    } else {
        jar.kind.label()
    }
}

pub(super) fn short(jar: &JarChange) -> &'static str {
    match jar.kind {
        JarKind::ArchiveMetadata => "ZIP",
        JarKind::Resource => "Data",
        JarKind::ClassAdded => "New",
        JarKind::ClassRemoved => "Gone",
        JarKind::LineNumbersOnly => "Lines",
        JarKind::Bytecode => "Code",
        JarKind::Signature => "Decl.",
        JarKind::Unclassified if jar.referenced_constant_methods > 0 => "Ref.",
        JarKind::Unclassified => "Other",
        JarKind::Unchanged => "Same",
    }
}

pub(super) fn detail(jar: &JarChange) -> String {
    let plural = |n| if n == 1 { "" } else { "s" };
    let mut detail = match jar.kind {
        JarKind::LineNumbersOnly => format!(
            "Only {} line number{} changed. Every other byte is identical.",
            jar.proven_line_cells,
            plural(jar.proven_line_cells)
        ),
        JarKind::Bytecode => {
            let n = jar.bytecode_methods;
            let signature = if jar.signature_changed {
                " Declarations also changed."
            } else {
                ""
            };
            format!(
                "{n} method{} with different instruction bytes or exception tables.{signature}",
                plural(n)
            )
        }
        JarKind::Signature => "Class, field or method declarations changed.".into(),
        JarKind::Unclassified => jar
            .reason
            .clone()
            .unwrap_or_else(|| "Inspect the raw differences.".into()),
        JarKind::ArchiveMetadata => "ZIP headers, entry order or compression changed.".into(),
        JarKind::ClassAdded | JarKind::ClassRemoved => format!(
            "{} method{}",
            jar.changed_methods,
            plural(jar.changed_methods)
        ),
        JarKind::Resource => "The uncompressed resource changed.".into(),
        JarKind::Unchanged => "Identical payloads.".into(),
    };
    let n = jar.referenced_constant_methods;
    if n > 0 {
        detail = format!(
            "{n} method{} with identical instructions refer{} to changed constant pool data. {detail}",
            plural(n),
            if n == 1 { "s" } else { "" }
        );
    }
    detail
}

impl ChangedFiles {
    pub(super) fn jar_choices(ui: &mut Ui, choice: &mut Option<JarKind>, counts: &JarCounts) {
        let title = if let Some(kind) = choice {
            format!("{}   ·   {}", kind.label(), counts.count(*kind))
        } else {
            format!("All entries   ·   {}", counts.total())
        };
        ComboBox::from_id_salt("jar-kind")
            .selected_text(title)
            .width(ui.available_width())
            .truncate()
            .show_ui(ui, |ui| {
                ui.selectable_value(choice, None, format!("All entries   {}", counts.total()));
                for kind in CATEGORIES {
                    let count = counts.count(kind);
                    if count != 0 || *choice == Some(kind) {
                        ui.selectable_value(
                            choice,
                            Some(kind),
                            format!("{}   {count}", kind.label()),
                        );
                    }
                }
            })
            .response
            .on_hover_text("Filter by the primary difference in each archive entry.");
    }
}
