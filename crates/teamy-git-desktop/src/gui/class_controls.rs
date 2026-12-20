use super::PickerAction;
use super::ReviewWindowState;
use super::jar_filter;
use super::theme;
use crate::domain::ClassDisplay;
use crate::domain::ClassSelection;
use crate::domain::ClassView;
use crate::domain::JarChange;
use crate::domain::JarKind;
use crate::domain::JavaSourceStatus;
use crate::domain::MethodEvidence;
use crate::domain::MethodKind;
use crate::git_review::GitReviewReader;
use crate::operations::FilesDiffOperation;
use crate::operations::OperationError;
use crate::window_ipc::MethodAction;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Id;
use eframe::egui::Label;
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
        let mut doc = if selection.view == ClassView::Source {
            self.cached_java()
                .ok_or_else(|| OperationError::InvalidInput {
                    detail: "Request Java from the current class view.".into(),
                })?
                .document(selection, true)?
        } else {
            let reader = GitReviewReader::open_source(&self.session.source)?;
            FilesDiffOperation::class_document(&reader, file.entry(), selection)?
        };
        if let Some(diff) = doc.source_diff.as_mut() {
            diff.mark_inline_edits();
        }
        self.replace_document(Some(doc));
        Ok(())
    }

    pub(super) fn class_view_action(&self, view: ClassView) -> PickerAction {
        let method = if view == ClassView::Raw {
            None
        } else {
            self.class_display()
                .and_then(|class| class.selection.method.clone())
        };
        PickerAction::Class(ClassSelection { view, method }, self.view.view_revision)
    }

    pub(super) fn class_controls(&self, ui: &mut Ui) -> Option<PickerAction> {
        let doc = self.document.as_ref()?;
        let (class, jar) = (doc.class.as_ref()?, doc.jar.as_ref()?);
        let mut view = class.selection.view;
        let mut methods = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            if ui
                .selectable_label(view == ClassView::Bytecode, "Bytecode")
                .on_hover_text("Instructions with original bytes, signatures and line numbers.")
                .clicked()
            {
                view = ClassView::Bytecode;
            }
            if ui
                .selectable_label(view == ClassView::Source, "Java")
                .on_hover_text("Decompile this class with a local Vineflower 1.12.0 provider. Configure TEAMY_GIT_VINEFLOWER and TEAMY_GIT_JAVA or JAVA_HOME.")
                .clicked() {
                view = ClassView::Source;
            }
            if ui
                .selectable_label(view == ClassView::Raw, "Raw bytes")
                .on_hover_text("Compare differing 16-byte blocks of the entire class.")
                .clicked()
            {
                view=ClassView::Raw;
            }
            if !class.methods.is_empty() {
                methods=method_button(ui, class);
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
        if let Some(source) = &class.source {
            java_note(ui, source, class.methods.len());
        }
        if methods {
            Some(PickerAction::Methods(MethodAction::open()))
        } else {
            (view != class.selection.view).then(|| self.class_view_action(view))
        }
    }
}

fn java_note(ui: &mut Ui, source: &JavaSourceStatus, count: usize) {
    let info = &source.provenance;
    let messages = info
        .base
        .iter()
        .chain(info.head.iter())
        .any(|record| !record.diagnostics.is_empty());
    let issues = messages || source.syntax_errors;
    let mut notes = Vec::new();
    if let Some(reason) = &source.fallback {
        notes.push(reason.clone());
    }
    if source.identical_text {
        notes.push(if source.method_focused {
            "Method text matches. Class bytes differ.".into()
        } else {
            "Java matches. Class bytes differ.".into()
        });
    }
    if messages {
        notes.push("Unresolved enum switch".into());
    }
    if source.syntax_errors {
        notes.push("Syntax errors in generated class".into());
    }
    if !source.method_focused && count != 0 {
        notes.push(format!(
            "{} of {count} changed {} mapped",
            source.mapped_methods,
            if count == 1 { "method" } else { "methods" }
        ));
    }
    let version = format!("Vineflower {}", info.version);
    notes.push(version);
    let color = if issues || source.fallback.is_some() {
        theme::WARNING
    } else {
        theme::MUTED
    };
    let text = notes.join("   ·   ");
    let mut help = format!(
        "{text}\nGenerated from the selected class only. Check bytecode for exact evidence.\nProvider SHA-256   {}",
        info.provider_sha256
    );
    for (side, record) in [("Base", &info.base), ("Head", &info.head)] {
        if let Some(record) = record {
            help.push('\n');
            help.push_str(side);
            help.push_str(" class SHA-256   ");
            help.push_str(&record.class_sha256);
            for message in &record.diagnostics {
                help.push('\n');
                help.push_str(message);
            }
        }
    }
    ui.add(Label::new(theme::secondary(text).size(13.).color(color)).truncate())
        .on_hover_text(help);
}

fn summary(ui: &mut Ui, class: &ClassDisplay, jar: &JarChange) {
    let mut detail = jar_filter::detail(jar);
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
        if let Some(evidence) = index_detail(method) {
            detail = format!("{evidence}\n{detail}");
        }
        match method.kind {
            MethodKind::Bytecode if method.code_changes.pool_indices_only.is_some() => {
                let extra = if method.code_changes.exception_table {
                    "   ·   Exceptions changed"
                } else {
                    ""
                };
                format!("{}{extra}", method_label(method))
            }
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

pub(super) fn method_label(method: &MethodEvidence) -> &'static str {
    match &method.code_changes.pool_indices_only {
        Some(index) if index.same_symbols() => "Indices · same symbols",
        Some(index) if index.changed_symbols > 0 => "Indices · changed symbols",
        Some(_) => "Indices · unresolved",
        None => kind_label(method.kind),
    }
}

pub(super) fn index_detail(method: &MethodEvidence) -> Option<String> {
    let indices = method.code_changes.pool_indices_only.as_ref()?;
    let mut details = format!(
        "Only constant pool indices differ in the instruction bytes. {} of {} indices changed.\n{} changed symbols, {} unresolved bootstrap references.",
        indices.changed_indices,
        indices.references,
        indices.changed_symbols,
        indices.unresolved_bootstraps
    );
    if method.code_changes.exception_table {
        details.push_str("\nThe exception table changed as well.");
    }
    if method.declaration_changed {
        details.push_str("\nThe declaration also changed.");
    }
    Some(details)
}

pub(super) fn kind_label(kind: MethodKind) -> &'static str {
    match kind {
        MethodKind::Added => "Added",
        MethodKind::Removed => "Removed",
        MethodKind::Bytecode => "Bytecode",
        MethodKind::Signature => "Signature",
        MethodKind::LineNumbersOnly => "Line numbers",
        MethodKind::ReferencedConstant => "Constant ref.",
        MethodKind::Unclassified => "Unclassified",
    }
}

fn method_button(ui: &mut Ui, class: &ClassDisplay) -> bool {
    let next = &class.selection;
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
    control
        .response
        .on_hover_text(format!(
            "{title}\nFind changed methods by name, descriptor or change type.   Ctrl+Shift+O"
        ))
        .clicked()
}
