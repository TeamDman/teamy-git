use super::ReviewWindowState;
use super::jar_filter;
use super::theme;
use crate::domain::ClassDisplay;
use crate::domain::ClassSelection;
use crate::domain::ClassView;
use crate::domain::JarChange;
use crate::domain::JarKind;
use crate::domain::MethodKey;
use crate::domain::MethodKind;
use crate::git_review::GitReviewReader;
use crate::operations::FilesDiffOperation;
use crate::operations::OperationError;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Id;
use eframe::egui::Label;
use eframe::egui::Popup;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use eframe::egui::vec2;

impl ReviewWindowState {
    pub(super) fn select_class(
        &mut self,
        selection: &ClassSelection,
    ) -> Result<(), OperationError> {
        let file = self
            .current_file()
            .ok_or_else(|| OperationError::InvalidInput {
                detail: "Choose a changed .class entry in a JAR review.".into(),
            })?;
        let reader = GitReviewReader::open_source(&self.session.source)?;
        let mut doc = FilesDiffOperation::class_document(&reader, file.entry(), selection)?;
        if let Some(diff) = doc.source_diff.as_mut() {
            diff.mark_inline_edits();
        }
        self.replace_document(Some(doc));
        Ok(())
    }

    pub(super) fn class_controls(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let Some(doc) = &self.document else { return };
        let (Some(class), Some(jar)) = (&doc.class, &doc.jar) else {
            return;
        };
        let mut next = class.selection.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            if ui
                .selectable_label(next.view == ClassView::Bytecode, "Bytecode")
                .on_hover_text("Instructions with original bytes, signatures and line numbers.")
                .clicked()
            {
                next.view = ClassView::Bytecode;
            }
            if ui
                .selectable_label(next.view == ClassView::Raw, "Raw bytes")
                .on_hover_text("Compare differing 16-byte blocks of the entire class.")
                .clicked()
            {
                next = ClassSelection {
                    view: ClassView::Raw,
                    method: None,
                };
            }
            if !class.methods.is_empty() && class.selection.view != ClassView::Raw {
                method_picker(ui, class, &mut next);
            }
            if ui.available_width() > 96. {
                summary(ui, class, jar);
            }
        });
        if class.truncated {
            ui.colored_label(
                theme::WARNING,
                "Output limited. Select a specific method for more detail.",
            );
        }
        if next != class.selection
            && let Err(e) = self.select_class(&next)
        {
            *notice = Some(e.to_string());
        }
    }
}

fn summary(ui: &mut Ui, class: &ClassDisplay, jar: &JarChange) {
    let detail = jar_filter::detail(jar);
    let label = if class.selection.view == ClassView::Raw {
        format!(
            "{}   ·   {} → {} bytes",
            jar.kind.label(),
            class.base.as_ref().map_or(0, |c| c.bytes),
            class.head.as_ref().map_or(0, |c| c.bytes)
        )
    } else if let Some(key) = &class.selection.method
        && let Some(method) = class
            .methods
            .iter()
            .find(|m| m.name == key.name && m.descriptor == key.descriptor)
    {
        match method.kind {
            MethodKind::Bytecode => code_label(
                method.code_changes.instructions,
                method.code_changes.exception_table,
            ),
            MethodKind::LineNumbersOnly => format!(
                "Only line numbers changed   ·   {} in method",
                method.proven_line_cells
            ),
            MethodKind::ReferencedConstant => "Referenced constant changed".into(),
            kind => kind_label(kind).into(),
        }
    } else {
        match jar.kind {
            JarKind::Bytecode if jar.signature_changed => "Code and declarations changed".into(),
            JarKind::Bytecode => code_label(
                class.methods.iter().any(|m| m.code_changes.instructions),
                class.methods.iter().any(|m| m.code_changes.exception_table),
            ),
            JarKind::LineNumbersOnly => format!(
                "{} line number{} changed   ·   All other bytes identical",
                jar.proven_line_cells,
                if jar.proven_line_cells == 1 { "" } else { "s" }
            ),
            JarKind::Unclassified if jar.referenced_constant_methods > 0 => {
                "Referenced constant changed   ·   Unclassified".into()
            }
            JarKind::Unclassified => format!("Unclassified   ·   {detail}"),
            _ => jar.kind.label().into(),
        }
    };
    let tint = jar_filter::tint(jar.kind);
    ui.add(Label::new(theme::secondary(label).size(13.).color(tint)).truncate())
        .on_hover_text(detail);
}

fn code_label(instructions: bool, exceptions: bool) -> String {
    match (instructions, exceptions) {
        (true, true) => "Instruction bytes and exception tables changed",
        (true, false) => "Instruction bytes changed",
        (false, true) => "Exception tables changed",
        _ => "Bytecode changed",
    }
    .into()
}

fn kind_label(kind: MethodKind) -> &'static str {
    match kind {
        MethodKind::Added => "Added",
        MethodKind::Removed => "Removed",
        MethodKind::Bytecode => "Bytecode",
        MethodKind::Signature => "Signature",
        MethodKind::LineNumbersOnly => "Lines",
        MethodKind::ReferencedConstant => "Constant",
        MethodKind::Unclassified => "Unclassified",
    }
}

fn method_picker(ui: &mut Ui, class: &ClassDisplay, next: &mut ClassSelection) {
    let n = class.methods.len();
    let all = if n == 1 {
        "1 changed method".to_owned()
    } else {
        format!("{n} changed methods")
    };
    let title = next
        .method
        .as_ref()
        .map_or_else(|| all.clone(), |m| format!("{}{}", m.name, m.descriptor));
    let width = ui
        .available_width()
        .clamp(104., if next.method.is_some() { 325. } else { 203. });
    let arrow = Id::new("class-method-arrow");
    let control = ui
        .allocate_ui(vec2(width, 27.), |ui| {
            Button::new(&title)
                .right_text(Atom::custom(arrow, [11., 10.]))
                .min_size(vec2(width, 27.))
                .truncate()
                .atom_ui(ui)
        })
        .inner;
    if let Some(rect) = control.rect(arrow) {
        let point = rect.center();
        let color = Stroke::new(1.4, theme::TEXT);
        for x in [-4., 4.] {
            ui.painter()
                .line_segment([point + vec2(x, -2.), point + vec2(0., 2.)], color);
        }
    }
    let button = control
        .response
        .on_hover_text(format!("{title}\nChoose by JVM name and descriptor."));
    let width = (ui.ctx().content_rect().width() - 50.).clamp(180., 550.);
    Popup::menu(&button).width(width).show(|ui| {
        ui.set_width(width);
        if ui
            .selectable_label(next.method.is_none(), format!("All   ·   {all}"))
            .clicked()
        {
            next.method = None;
            ui.close();
        }
        ui.separator();
        ScrollArea::vertical()
            .max_height(300.)
            .show_rows(ui, 27., n, |ui, rows| {
                for row in rows {
                    let m = &class.methods[row];
                    let selected = next
                        .method
                        .as_ref()
                        .is_some_and(|k| m.name == k.name && m.descriptor == k.descriptor);
                    let title = format!("{}{}", m.name, m.descriptor);
                    let label = RichText::new(format!("{:<13}{title}", kind_label(m.kind)))
                        .monospace()
                        .size(13.);
                    if ui
                        .add_sized(
                            [ui.available_width(), 27.],
                            Button::selectable(selected, label).truncate(),
                        )
                        .on_hover_text(title)
                        .clicked()
                    {
                        next.method = Some(MethodKey {
                            name: m.name.clone(),
                            descriptor: m.descriptor.clone(),
                        });
                        ui.close();
                    }
                }
            });
    });
}
