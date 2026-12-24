use super::VariantViewer;
use super::class_controls;
use super::theme;
use crate::domain::ClassSelection;
use crate::domain::ClassView;
use crate::domain::MethodKey;
use crate::window_ipc::MethodAction;
use crate::window_ipc::VariantAction as Action;
use eframe::egui::Context;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::Ui;

impl VariantViewer {
    fn select_class(&self, selection: ClassSelection) -> Action {
        Action::Show {
            path: Some(self.info.path.clone()),
            left: Some(self.info.left.session_id.clone()),
            right: Some(self.info.right.session_id.clone()),
            side: Some(self.info.side),
            class: Some(selection),
        }
    }

    pub(super) fn class_controls(&self, ui: &mut Ui) -> Option<Action> {
        let class = self.class.as_ref()?;
        let jar = self.info.jar.as_ref()?;
        let mut action = None;
        let mut separate = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let mut view = class.selection.view;
            ui.selectable_value(&mut view, ClassView::Bytecode, "Bytecode")
                .on_hover_text("Compare the instructions in these two versions.");
            ui.selectable_value(&mut view, ClassView::Raw, "Raw bytes")
                .on_hover_text("Compare differing 16-byte blocks of the entire class.");
            if view != class.selection.view {
                action = Some(self.select_class(ClassSelection { view, method: None }));
            }
            if !class.methods.is_empty()
                && (class_controls::method_button(ui, class)
                    || ui.input_mut(|i| {
                        i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::O)
                    }))
            {
                action = Some(Action::Methods {
                    query: String::new(),
                });
            }
            if ui.available_width() < 200. {
                separate = true;
            } else {
                class_controls::summary(ui, class, jar);
            }
        });
        if separate {
            class_controls::summary(ui, class, jar);
        }
        if class.truncated {
            ui.colored_label(
                theme::palette(ui).warning_color(),
                "Listing truncated. Select a method for more detail.",
            );
        }
        action
    }

    pub(super) fn show_methods(&mut self, ctx: &Context, error: Option<&str>) -> Option<Action> {
        let picker = self.methods.as_mut()?;
        let class = self.class.as_deref()?;
        picker.error = error.map(str::to_owned);
        let event = picker.show(ctx, class, self.info.right.session_revision)?;
        let method = match event {
            MethodAction::Pick { number, .. } => {
                let m = picker.visible_method(class, number)?;
                Some(MethodKey {
                    name: m.name.clone(),
                    descriptor: m.descriptor.clone(),
                })
            }
            MethodAction::All { .. } => None,
            MethodAction::Dismiss => return Some(Action::Dismiss),
            MethodAction::Open { query } => return Some(Action::Methods { query }),
        };
        Some(self.select_class(ClassSelection {
            view: ClassView::Bytecode,
            method,
        }))
    }
}
