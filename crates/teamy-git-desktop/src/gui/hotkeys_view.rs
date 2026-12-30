use super::keybinding::Capture;
use super::keybinding::Hotkeys;
use super::theme;
use cloud_terrastodon_ui_shell::reflected_table::ReflectedTable;
use cloud_terrastodon_ui_shell::reflected_table_column::ReflectedTableColumn;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use eframe::egui::Button;
use eframe::egui::ComboBox;
use eframe::egui::Context;
use eframe::egui::Id;
use eframe::egui::RichText;
use eframe::egui::Ui;
use facet::Facet;
use std::collections::HashMap;
use teamy_git_review::hotkeys::ActionId;
use teamy_git_review::hotkeys::Chord;
use teamy_git_review::hotkeys::HotkeyEdit;
use teamy_git_review::hotkeys::HotkeyRegistry;
use teamy_git_review::hotkeys::KEY_NAMES;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
struct HotkeyRow {
    id: String,
    action: String,
    shortcut: String,
    category: String,
    when: String,
    origin: String,
}

impl HotkeyRow {
    fn row_id(&self) -> Id {
        Id::new(("teamy-git-hotkey", &self.id, &self.shortcut))
    }

    fn selection(&self) -> (ActionId, Option<Chord>) {
        let key =
            (self.shortcut != "Unbound").then(|| self.shortcut.parse().expect("validated key"));
        (self.id.parse().expect("registered action"), key)
    }
}

fn hotkey_rows(registry: &HotkeyRegistry) -> Vec<HotkeyRow> {
    let mut rows = Vec::new();
    for mut info in registry.actions() {
        if info.keys.is_empty() {
            info.keys.push("Unbound".to_owned());
        }
        for shortcut in info.keys {
            rows.push(HotkeyRow {
                id: info.action.clone(),
                action: info.label.clone(),
                shortcut,
                category: info.category.clone(),
                when: info.when.clone(),
                origin: info.origin.clone(),
            });
        }
    }
    rows
}

fn render_shortcut(ui: &mut Ui, value: ReflectedValue<'_>) {
    if let Some(shortcut) = value.get::<String>() {
        ui.label(RichText::new(shortcut).monospace().strong());
    }
}

pub(super) fn show(ui: &mut Ui, state: &mut Hotkeys) {
    ui.horizontal_wrapped(|ui| {
        ui.heading("Hotkeys");
        if ui
            .button("Refresh")
            .on_hover_text("Reload keybindings.json")
            .clicked()
        {
            state.refresh(ui.ctx());
        }
        if ui
            .button("Copy JSON path")
            .on_hover_text(state.store.path.display().to_string())
            .clicked()
        {
            ui.ctx().copy_text(state.store.path.display().to_string());
        }
        if ui
            .add_enabled(
                !state.current.registry.file().overrides.is_empty(),
                Button::new("Reset all…"),
            )
            .clicked()
        {
            state.confirm_reset = Some(state.current.source.revision());
        }
    });
    ui.label("Select an action to edit its keys. Shortcuts pause while typing or recording.");
    if let Some(error) = &state.error {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("Using last valid bindings. {error}"),
        );
    }
    if let Some(message) = &state.message {
        ui.label(message);
    }
    if let Some((action, key)) = state.selected {
        selection_controls(ui, state, action, key);
    }
    let rows = hotkey_rows(&state.current.registry);
    let columns = [
        ReflectedTableColumn::<()>::new("Action", "action")
            .with_width(310.0)
            .with_row_link()
            .with_identifier("id")
            .with_secondary_text("id"),
        ReflectedTableColumn::new("Shortcut", "shortcut")
            .with_width(158.0)
            .with_cell_renderer(render_shortcut),
        ReflectedTableColumn::new("Category", "category")
            .with_width(120.0)
            .groupable(),
        ReflectedTableColumn::new("When", "when")
            .with_width(166.0)
            .groupable(),
        ReflectedTableColumn::new("Origin", "origin")
            .with_width(100.0)
            .groupable(),
    ];
    let _ = ReflectedTable::new("teamy-git-hotkeys", &columns)
        .without_selection()
        .with_result_count()
        .with_search_hint("Search actions, keys, categories or context")
        .initially_sorted_by("action")
        .show_explorable_with_activation(
            ui,
            &rows,
            HotkeyRow::row_id,
            &mut HashMap::new(),
            |row| {
                state.selected = Some(row.selection());
                state.message = None;
            },
        );
}

fn selection_controls(ui: &mut Ui, state: &mut Hotkeys, id: ActionId, key: Option<Chord>) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(id.display().1);
        ui.monospace(id.name());
        if let Some(key) = key {
            ui.monospace(key.to_string());
        }
        if !id.editable() {
            ui.label("Handled by the shell (read-only)");
            return;
        }
        let revision = state.current.source.revision();
        if ui
            .add_enabled(key.is_some(), Button::new("Change…"))
            .clicked()
        {
            state.start_capture(id, key);
        }
        if ui.button("Add…").clicked() {
            state.start_capture(id, None);
        }
        if ui
            .add_enabled(key.is_some(), Button::new("Remove"))
            .on_hover_text(
                "Remove only this shortcut. Removing the last shortcut unbinds the action.",
            )
            .clicked()
        {
            state.apply(ui.ctx(), HotkeyEdit::Remove(id, key), &revision);
        }
        if ui
            .add_enabled(
                state.current.registry.is_overridden(id),
                Button::new("Reset"),
            )
            .on_hover_text("Restore this action's defaults")
            .clicked()
        {
            state.apply(ui.ctx(), HotkeyEdit::Reset(Some(id)), &revision);
        }
    });
}

fn choose_key(ui: &mut Ui, capture: &mut Capture) {
    ui.label("Press a shortcut or choose a key and modifiers. Escape cancels.");
    ui.horizontal_wrapped(|ui| {
        let mut key = capture.chord.map(Chord::key);
        ComboBox::from_id_salt("record-key")
            .selected_text(key.unwrap_or("Choose key"))
            .show_ui(ui, |ui| {
                for &option in KEY_NAMES {
                    ui.selectable_value(&mut key, Some(option), option);
                }
            });
        if let Some(key) = key {
            let mut chord = capture
                .chord
                .unwrap_or_else(|| Chord::new(key, false, false, false).expect("supported key"));
            ui.checkbox(&mut chord.ctrl, "Ctrl");
            ui.checkbox(&mut chord.alt, "Alt");
            ui.checkbox(&mut chord.shift, "Shift");
            capture.chord = Chord::new(key, chord.ctrl, chord.alt, chord.shift);
            capture.error = None;
        }
    });
    if let Some(key) = capture.chord {
        ui.monospace(key.to_string());
    }
}

pub(super) fn editor(ctx: &Context, state: &mut Hotkeys) {
    let revision = state.current.source.revision();
    if let Some(base) = state.confirm_reset.clone() {
        let response = theme::picker_modal(ctx, "reset-all-hotkeys").show(ctx, |ui| {
            ui.heading("Restore all default shortcuts?");
            ui.label("This removes all of your custom bindings.");
            if ui.button("Restore defaults").clicked() {
                state.apply(ctx, HotkeyEdit::Reset(None), &base);
                state.confirm_reset = None;
            }
            if ui.button("Cancel").clicked() {
                state.confirm_reset = None;
            }
        });
        if response.should_close() {
            state.confirm_reset = None;
        }
        return;
    }
    let Some(mut capture) = state.capture.take() else {
        return;
    };
    let mut close = false;
    let response = theme::picker_modal(ctx, "edit-hotkey").show(ctx, |ui| {
        ui.set_max_width(480.0);
        ui.heading(capture.action.display().1);
        ui.monospace(capture.action.name());
        choose_key(ui, &mut capture);
        let edit = capture.edit();
        let error = if capture.revision == revision {
            state
                .error
                .clone()
                .or_else(|| capture.error.clone())
                .or_else(|| {
                    edit.and_then(|edit| state.current.registry.edited(edit).err())
                        .map(|e| e.to_string())
                })
        } else {
            Some(
                "Bindings changed while editing. Cancel and select the current binding.".to_owned(),
            )
        };
        if let Some(message) = error.as_ref().or(state.message.as_ref()) {
            ui.colored_label(ui.visuals().error_fg_color, message);
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(edit.is_some() && error.is_none(), Button::new("Save"))
                .clicked()
                && let Some(edit) = edit
                && state.apply(ctx, edit, &capture.revision)
            {
                state.selected = Some((capture.action, capture.chord));
                close = true;
            }
            if ui.button("Cancel").clicked() {
                close = true;
            }
        });
    });
    if !close && !response.should_close() {
        state.capture = Some(capture);
    }
}
