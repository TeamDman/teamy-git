use super::chord_recorder_box::show_chord_recorder_box;
use super::hotkey_capture::HotkeyCapture;
use super::keybinding::Hotkeys;
use super::keycap_pills;
use super::theme;
use cloud_terrastodon_ui_shell::reflected_table::ReflectedTable;
use cloud_terrastodon_ui_shell::reflected_table_column::ReflectedTableColumn;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::CornerRadius;
use eframe::egui::Frame;
use eframe::egui::Id;
use eframe::egui::Key;
use eframe::egui::Margin;
use eframe::egui::Memory;
use eframe::egui::Modifiers;
use eframe::egui::PointerButton;
use eframe::egui::RichText;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use facet::Facet;
use std::collections::HashMap;
use std::time::Instant;
use teamy_git_review::hotkeys::ActionId;
use teamy_git_review::hotkeys::HotkeyConflict;
use teamy_git_review::hotkeys::HotkeyEdit;
use teamy_git_review::hotkeys::HotkeyRegistry;
use teamy_git_review::hotkeys::KeySequence;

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

    fn sequence(&self) -> Option<KeySequence> {
        (self.shortcut != "Unbound").then(|| self.shortcut.parse().expect("validated key"))
    }

    fn selection(&self) -> (ActionId, Option<KeySequence>) {
        (self.id.parse().expect("registered action"), self.sequence())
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
        keycap_pills::show_shortcut_cell(ui, shortcut);
    }
}

fn show_header(ui: &mut Ui, state: &mut Hotkeys) {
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
            state.stop_search_recording();
            state.confirm_reset = Some(state.current.source.revision());
        }
    });
    ui.label("Select an action to edit its keys, double-click or press Enter to record. Supports single strokes and two-key chords.");
    if let Some(status) = state.chord_status(Instant::now()) {
        ui.colored_label(theme::palette(ui).accent_color(), status);
    }
    if let Some(error) = &state.error {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("Using last valid bindings. {error}"),
        );
    }
    if let Some(message) = &state.message {
        ui.label(message);
    }
}

pub(super) fn show(ui: &mut Ui, state: &mut Hotkeys) {
    show_header(ui, state);
    if let Some((action, key)) = state.selected {
        selection_controls(ui, state, action, key);
    }
    let columns = [
        ReflectedTableColumn::<()>::new("Action", "action")
            .with_width(310.0)
            .with_row_link()
            .with_identifier("id")
            .with_secondary_text("id"),
        ReflectedTableColumn::new("Shortcut", "shortcut")
            .with_width(184.0)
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
    let table = ReflectedTable::new("teamy-git-hotkeys", &columns)
        .without_selection()
        .with_result_count()
        .with_search_hint("Search actions, keys, categories or context")
        .initially_sorted_by("action");
    let started_recording = show_record_search_bar(ui, state, &table);
    let current_search = table.search_text(ui);
    if let Some(synced) = state.search_recorder.sync_with_table(&current_search) {
        table.set_search_text(ui, synced);
    }
    let mut rows = hotkey_rows(&state.current.registry);
    if state.search_recorder.active_filter_sequence().is_some() {
        rows.retain(|row| state.search_recorder.matches_shortcut(row.sequence()));
    }
    let double_clicked = ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary));
    let _ = table.show_explorable_with_activation(
        ui,
        &rows,
        HotkeyRow::row_id,
        &mut HashMap::new(),
        |row| {
            let selection = row.selection();
            let same_row = state.selected == Some(selection);
            state.selected = Some(selection);
            state.message = None;
            if double_clicked && same_row && selection.0.editable() {
                state.start_capture(selection.0, selection.1);
            }
        },
    );
    if !started_recording && state.recording_search() && ui.ctx().text_edit_focused() {
        state.stop_search_recording();
    }
    if !state.shortcuts_suspended()
        && !state.has_pending_chord()
        && !super::keybinding::typing(ui.ctx())
        && ui.ctx().memory(Memory::focused).is_none()
        && let Some((action, key)) = state.selected
        && action.editable()
        && ui
            .ctx()
            .input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
    {
        state.start_capture(action, key);
    }
}

fn show_record_search_bar(
    ui: &mut Ui,
    state: &mut Hotkeys,
    table: &ReflectedTable<'_, ()>,
) -> bool {
    let mut started_recording = false;
    let recording = state.recording_search();
    let palette = theme::palette(ui);
    ui.horizontal_wrapped(|ui| {
        let toggle = if recording {
            ui.add(
                Button::new(
                    RichText::new("Recording keys… (Esc to stop)")
                        .strong()
                        .color(palette.accent_ink_color()),
                )
                .fill(palette.accent_color())
                .stroke(Stroke::NONE),
            )
            .on_hover_text("Click or press Escape to stop recording keys")
        } else {
            ui.button("Record keys")
                .on_hover_text("Record a key combination or two-stroke chord to filter the table")
        };
        if toggle.clicked() {
            if recording {
                state.stop_search_recording();
            } else {
                state.start_search_recording(ui.ctx());
                started_recording = true;
            }
        }
        let has_filter = state.search_recorder.active_filter_sequence().is_some()
            || !table.search_text(ui).is_empty()
            || state.search_recorder.error().is_some();
        if ui
            .add_enabled(has_filter, Button::new("Clear"))
            .on_hover_text("Clear recorded shortcut filter and search text")
            .clicked()
        {
            state.search_recorder.clear();
            table.set_search_text(ui, String::new());
        }
        if let Some(sequence) = state.search_recorder.active_filter_sequence() {
            ui.label(RichText::new("Filtering by:").weak());
            keycap_pills::show_key_sequence_pills(ui, sequence, true);
        }
        if recording {
            let held = state.search_recorder.held_modifiers();
            if !held.is_empty() {
                keycap_pills::show_modifier_preview_pill(ui, held, true);
            } else if state.search_recorder.active_filter_sequence().is_none() {
                ui.label(
                    RichText::new("Press any key combination or 2-key chord…")
                        .weak()
                        .size(13.0),
                );
            }
        }
        if let Some(error) = state.search_recorder.error() {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    });
    started_recording
}

fn selection_controls(ui: &mut Ui, state: &mut Hotkeys, id: ActionId, key: Option<KeySequence>) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(id.display().1);
        ui.monospace(id.name());
        if let Some(key) = key {
            keycap_pills::show_key_sequence_pills(ui, key, true);
        } else {
            ui.label(RichText::new("Unbound").weak().italics());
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

fn show_confirm_reset(ctx: &Context, state: &mut Hotkeys, base: &str) {
    let response = theme::picker_modal(ctx, "reset-all-hotkeys").show(ctx, |ui| {
        ui.heading("Restore all default shortcuts?");
        ui.label("This removes all of your custom bindings.");
        ui.horizontal(|ui| {
            if ui.button("Restore defaults").clicked() {
                state.apply(ctx, HotkeyEdit::Reset(None), base);
                state.confirm_reset = None;
            }
            if ui.button("Cancel").clicked() {
                state.confirm_reset = None;
            }
        });
    });
    if response.should_close() {
        state.confirm_reset = None;
    }
}

fn show_conflict_warnings(ui: &mut Ui, conflicts: &[HotkeyConflict]) {
    if conflicts.is_empty() {
        return;
    }
    ui.add_space(6.0);
    let err_color = ui.visuals().error_fg_color;
    Frame::NONE
        .fill(err_color.gamma_multiply(0.10))
        .stroke(Stroke::new(1.0, err_color))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            for conflict in conflicts {
                ui.colored_label(err_color, conflict.describe());
            }
        });
}

fn capture_validation_error(
    state: &Hotkeys,
    capture: &HotkeyCapture,
    revision: &str,
    conflicts: &[HotkeyConflict],
) -> Option<String> {
    if capture.revision != revision {
        return Some(
            "Bindings changed while editing. Cancel and select the current binding.".to_owned(),
        );
    }
    if let Some(err) = &state.error {
        return Some(err.clone());
    }
    if let Some(err) = capture.recorder.error() {
        return Some(err.to_owned());
    }
    if let Some(stroke) = capture
        .recorded()
        .and_then(KeySequence::reserved_for_clipboard)
    {
        return Some(format!(
            "{stroke} is reserved for the system clipboard. Choose another shortcut."
        ));
    }
    if conflicts.is_empty() {
        return capture
            .edit()
            .and_then(|edit| state.current.registry.edited(edit).err())
            .map(|error| error.to_string());
    }
    None
}

pub(super) fn editor(ctx: &Context, state: &mut Hotkeys) {
    let revision = state.current.source.revision();
    if let Some(base) = state.confirm_reset.clone() {
        show_confirm_reset(ctx, state, &base);
        return;
    }
    let Some(mut capture) = state.capture.take() else {
        return;
    };
    let mut close = false;
    let response = theme::picker_modal(ctx, "edit-hotkey").show(ctx, |ui| {
        ui.set_min_width(440.0);
        ui.set_max_width(520.0);
        ui.heading(capture.action.display().1);
        ui.horizontal_wrapped(|ui| {
            ui.monospace(capture.action.name());
            ui.label(RichText::new(format!("· When: {}", capture.action.scope().label())).weak());
        });
        ui.add_space(4.0);
        if let Some(original) = capture.original {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Current binding:").weak());
                keycap_pills::show_key_sequence_pills(ui, original, true);
            });
        } else {
            ui.label(RichText::new("Adding an alternate binding").weak());
        }
        ui.add_space(6.0);
        show_chord_recorder_box(ui, &capture.recorder);
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Press any combination of Ctrl, Alt, Shift or Super + key. Press a second key for a chord (for example Ctrl+K Ctrl+S). Esc clears first, then cancels.",
            )
            .weak()
            .size(12.5),
        );

        let recorded = capture.recorded();
        let edit = capture.edit();
        let conflicts = recorded.map_or_else(Vec::new, |seq| {
            state
                .current
                .registry
                .conflicts_for(capture.action, seq, capture.original)
        });
        let error = capture_validation_error(state, &capture, &revision, &conflicts);
        show_conflict_warnings(ui, &conflicts);
        if let Some(message) = error.as_ref().or(state.message.as_ref()) {
            ui.add_space(4.0);
            ui.colored_label(ui.visuals().error_fg_color, message);
        }

        ui.add_space(10.0);
        let can_save = edit.is_some() && conflicts.is_empty() && error.is_none();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(can_save, Button::new("Save")).clicked()
                && let Some(edit) = edit
                && state.apply(ctx, edit, &capture.revision)
            {
                state.selected = Some((capture.action, capture.recorded()));
                close = true;
            }
            if ui
                .add_enabled(
                    recorded.is_some() || capture.recorder.error().is_some(),
                    Button::new("Clear"),
                )
                .clicked()
            {
                capture.recorder.restart();
                state.message = None;
            }
            if !capture.recorder.is_recording() && ui.button("Record again").clicked() {
                capture.recorder.restart();
                state.message = None;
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
