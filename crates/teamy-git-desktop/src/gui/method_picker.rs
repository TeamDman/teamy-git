use super::PickerList;
use super::PickerRow;
use super::method_status::method_detail;
use super::theme;
use crate::domain::ClassDisplay;
use crate::domain::ClassView;
use crate::domain::MethodEvidence;
use crate::domain::MethodKind;
use crate::domain::Revision;
use crate::domain::readable_descriptors;
use crate::window_ipc::MethodAction as Action;
use crate::window_ipc::MethodPickerSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Layout;
use eframe::egui::Ui;
use std::mem;

#[derive(Debug)]
pub(super) struct MethodPicker {
    query: String,
    visible: Vec<usize>,
    signatures: Vec<String>,
    list: PickerList,
    focus: bool,
    pub error: Option<String>,
}

impl MethodPicker {
    pub const LIMIT: usize = 256;

    pub fn new(class: &ClassDisplay, query: String) -> Self {
        let mut picker = Self {
            query,
            visible: Vec::new(),
            signatures: readable_descriptors(class.methods.iter().map(|m| m.descriptor.as_str())),
            list: PickerList::default(),
            focus: true,
            error: None,
        };
        picker.filter(class);
        picker
    }

    pub fn target(class: &ClassDisplay) -> ClassView {
        match class.selection.view {
            ClassView::Source => ClassView::Source,
            ClassView::Raw | ClassView::Bytecode => ClassView::Bytecode,
        }
    }

    fn filter(&mut self, class: &ClassDisplay) {
        let query = self.query.to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        self.visible.clear();
        self.error = None;
        let mut current = 0;
        for (index, m) in class.methods.iter().enumerate() {
            if !words.is_empty() {
                let name = format!(
                    "{}{} {} {}",
                    m.name,
                    m.descriptor,
                    self.signatures[index],
                    m.code_changes.search_labels(m.kind)
                )
                .to_lowercase();
                if !words.iter().all(|word| name.contains(*word)) {
                    continue;
                }
            }
            if class
                .selection
                .method
                .as_ref()
                .is_some_and(|key| key.name == m.name && key.descriptor == m.descriptor)
            {
                current = self.visible.len();
            }
            self.visible.push(index);
        }
        self.list = PickerList::at(current);
    }

    pub fn visible_method<'a>(
        &self,
        class: &'a ClassDisplay,
        number: usize,
    ) -> Option<&'a MethodEvidence> {
        let index = number.checked_sub(1)?;
        self.visible.binary_search(&index).ok()?;
        class.methods.get(index)
    }

    pub fn snapshot(&self, class: &ClassDisplay) -> MethodPickerSnapshot {
        let index = self.visible.get(self.list.selected).copied();
        MethodPickerSnapshot {
            total_count: class.methods.len(),
            visible_count: self.visible.len(),
            target_view: Self::target(class),
            selected_number: index.map(|i| i + 1),
            selected: index.and_then(|i| class.methods.get(i).cloned()),
        }
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        class: &ClassDisplay,
        revision: Revision,
    ) -> Option<Action> {
        let palette = theme::palette_from_ctx(ctx);
        let modal = theme::modal("changed-methods")
            .frame(
                Frame::window(&ctx.global_style())
                    .inner_margin(20.)
                    .fill(palette.canvas_color()),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 108.).min(764.));
                let mut action = None;
                ui.horizontal(|ui| {
                    ui.label(theme::title("Changed methods", 21.));
                    ui.label(theme::secondary(
                        if Self::target(class) == ClassView::Source {
                            "Java"
                        } else {
                            "Bytecode"
                        },
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::new("Close   Esc").frame_when_inactive(false))
                            .clicked()
                        {
                            ui.close();
                        }
                        if ui
                            .button(if Self::target(class) == ClassView::Source {
                                "Whole class"
                            } else {
                                "All changes"
                            })
                            .clicked()
                        {
                            action = Some(Action::All {
                                expected_view_revision: revision,
                            });
                        }
                    });
                });
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    let field = ui.add(
                        PickerList::query_field(ui, &mut self.query)
                            .hint_text("Find a method, parameter or change")
                            .desired_width((ui.available_width() - 116.).max(100.))
                            .char_limit(Self::LIMIT)
                            .margin(8),
                    );
                    if mem::take(&mut self.focus) {
                        field.request_focus();
                    }
                    if field.changed() {
                        self.filter(class);
                    }
                    ui.label(theme::secondary(format!(
                        "{} of {}",
                        self.visible.len(),
                        class.methods.len()
                    )));
                });
                if let Some(message) = &self.error {
                    ui.colored_label(palette.warning_color(), message);
                }
                if self.visible.is_empty() {
                    ui.label(theme::secondary(
                        "No changed methods match. Try a shorter name or part of a descriptor.",
                    ));
                    return action;
                }
                let height =
                    ctx.viewport_rect().height() - if self.error.is_some() { 245. } else { 210. };
                let pick =
                    self.list
                        .show(ui, self.visible.len(), height, true, |ui, i, selected| {
                            let index = self.visible[i];
                            row(ui, class, index, &self.signatures[index], selected)
                        });
                action.or_else(|| {
                    pick.map(|i| Action::Pick {
                        number: self.visible[i] + 1,
                        expected_view_revision: revision,
                    })
                })
            });
        if modal.should_close() {
            Some(Action::Dismiss)
        } else {
            modal.inner
        }
    }
}

fn row(ui: &mut Ui, class: &ClassDisplay, index: usize, signature: &str, selected: bool) -> bool {
    let method = &class.methods[index];
    let (before, after) = (method.base_code_bytes, method.head_code_bytes);
    let size = match (before, after) {
        (Some(a), Some(b)) if a == b => format!("{a} B"),
        (Some(a), Some(b)) => format!("{a} → {b} B"),
        (Some(n), None) | (None, Some(n)) => format!("{n} B"),
        (None, None) => String::new(),
    };
    let java = class.selection.view == ClassView::Source;
    let mapped = java
        && class
            .java_methods
            .iter()
            .any(|m| m.method.name == method.name && m.method.descriptor == method.descriptor);
    let location = if !java {
        size
    } else if mapped {
        "Exact Java range".into()
    } else {
        "Whole class".into()
    };
    let palette = theme::palette(ui);
    let tint = match method.kind {
        MethodKind::Removed => palette.error_color(),
        MethodKind::Added => palette.added_color(),
        MethodKind::Unclassified | MethodKind::ReferencedConstant => palette.warning_color(),
        MethodKind::LineNumbersOnly => palette.muted_color(),
        _ => palette.accent_color(),
    };
    let kind = method.code_changes.label(method.kind);
    let tip = format!(
        "{}{}\n{}   ·   {location}",
        method.name,
        method.descriptor,
        method_detail(method)
    );
    PickerRow {
        number: index + 1,
        kind,
        title: &method.name,
        detail: signature,
        location: &location,
        tip: &tip,
    }
    .styled(
        ui,
        selected,
        tint,
        theme::secondary(signature).size(13.).into(),
    )
}

#[test]
fn keyboard_search_chooses_exact_overload_and_escape_cancels() {
    use crate::domain::ClassSelection;
    use crate::domain::CodeChanges;
    use crate::domain::PoolIndexChanges;
    use eframe::egui::Event;
    use eframe::egui::Key;
    use eframe::egui::Modifiers;
    use eframe::egui::RawInput;

    let mut methods = ["()V", "(I)V", "(J)V"].map(|descriptor| MethodEvidence {
        name: "run".into(),
        descriptor: descriptor.into(),
        kind: MethodKind::Bytecode,
        base_code_bytes: Some(2),
        head_code_bytes: Some(3),
        code_changes: CodeChanges {
            instructions: true,
            exception_table: false,
            catch_change: None,
            referenced_constant: false,
            first_constant_pc: None,
            pool_indices_only: None,
        },
        declaration_changed: false,
        proven_line_cells: 0,
    });
    methods[1].code_changes.pool_indices_only = Some(PoolIndexChanges {
        references: 1,
        changed_indices: 1,
        ..Default::default()
    });
    methods[1].base_code_bytes = Some(3);
    let class = ClassDisplay {
        selection: ClassSelection::default(),
        base: None,
        head: None,
        methods: methods.into(),
        truncated: false,
        reference_head_line: None,
        java_methods: Vec::new(),
        source: None,
    };
    let typed = MethodPicker::new(&class, "run long".into());
    assert_eq!(typed.snapshot(&class).selected_number, Some(3));
    assert_eq!(typed.snapshot(&class).visible_count, 1);
    let symbols = MethodPicker::new(&class, "bytecode indices same".into());
    assert_eq!(symbols.snapshot(&class).selected_number, Some(2));
    assert_eq!(symbols.snapshot(&class).visible_count, 1);
    let mut picker = MethodPicker::new(&class, String::new());
    let revision = Revision::new(1).unwrap();
    let ctx = Context::default();
    theme::configure(&ctx);
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let frame = |p: &mut MethodPicker, events: Vec<Event>| {
        let mut action = None;
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |_| {
                if let Some(a) = p.show(&ctx, &class, revision) {
                    action = Some(a);
                }
            },
        )
        .textures_delta
        .clear();
        action
    };
    assert_eq!(frame(&mut picker, vec![]), None);
    assert_eq!(frame(&mut picker, vec![key(Key::ArrowDown)]), None);
    assert_eq!(picker.snapshot(&class).selected_number, Some(2));
    assert_eq!(frame(&mut picker, vec![Event::Text("ru".into())]), None);
    assert_eq!(frame(&mut picker, vec![key(Key::ArrowUp)]), None);
    assert_eq!(picker.snapshot(&class).selected_number, Some(3));
    assert_eq!(frame(&mut picker, vec![Event::Text("n (j)".into())]), None);
    assert_eq!(picker.query, "run (j)");
    assert_eq!(picker.snapshot(&class).selected_number, Some(3));
    assert_eq!(
        frame(&mut picker, vec![key(Key::Enter)]),
        Some(Action::Pick {
            number: 3,
            expected_view_revision: revision
        })
    );
    assert_eq!(
        frame(&mut picker, vec![key(Key::Escape)]),
        Some(Action::Dismiss)
    );
}
