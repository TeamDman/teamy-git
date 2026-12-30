use super::PaletteAction;
use super::PaletteEntry;
use super::PickerList;
use super::PickerRow;
use super::ReviewWindowState;
use super::SessionLauncherState;
use super::theme;
use crate::window_ipc::CommandPaletteSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::Frame;
#[cfg(test)]
use eframe::egui::Key;
use eframe::egui::Layout;
#[cfg(test)]
use eframe::egui::Modifiers;
use eframe::egui::Ui;
use std::mem;
use teamy_git_review::hotkeys::ActionId;
use teamy_git_review::hotkeys::HotkeyRegistry;
use teamy_git_review::hotkeys::KeySequence;

#[derive(Debug)]
pub(super) struct CommandPalette {
    query: String,
    focus: bool,
    list: PickerList,
}

impl CommandPalette {
    pub fn new(query: String) -> Self {
        Self {
            query,
            focus: true,
            list: PickerList::at(0),
        }
    }

    pub fn button(ui: &mut Ui, compact: bool) -> bool {
        let keys = super::keybinding::registry(ui.ctx()).shortcut(ActionId::Commands);
        let primary = keys.split(" / ").next().unwrap_or_default();
        let text = if primary.is_empty() {
            "Commands".to_owned()
        } else if compact {
            primary.to_owned()
        } else {
            format!("Commands   {primary}")
        };
        ui.add(Button::new(theme::secondary(text).size(13.)).frame_when_inactive(false))
            .on_hover_text(format!("Commands, shortcuts and CLI equivalents   {keys}"))
            .clicked()
    }

    fn matches(
        &self,
        launcher: &SessionLauncherState,
        review: Option<&ReviewWindowState>,
        registry: &HotkeyRegistry,
    ) -> Vec<PaletteEntry> {
        let mut all = review.map_or_else(|| PaletteEntry::launcher(launcher), PaletteEntry::review);
        for entry in &mut all {
            entry.resolve_shortcut(registry);
        }
        let words = self.query.to_ascii_lowercase();
        // Ctrl+P is an exact shortcut, not a prefix of Ctrl+Plus.
        if words.contains('+')
            && let Ok(sequence) = words.parse::<KeySequence>()
        {
            let key = sequence.to_string();
            all.retain(|entry| entry.shortcut.split(" / ").any(|s| s == key));
        } else {
            all.retain(|entry| entry.matches(&words));
        }
        all
    }

    pub fn snapshot(
        &self,
        launcher: &SessionLauncherState,
        review: Option<&ReviewWindowState>,
        registry: &HotkeyRegistry,
    ) -> CommandPaletteSnapshot {
        let entries = self.matches(launcher, review, registry);
        CommandPaletteSnapshot {
            query: self.query.clone(),
            selected_number: (!entries.is_empty())
                .then(|| (self.list.selected + 1).min(entries.len())),
            commands: entries.iter().map(PaletteEntry::info).collect(),
        }
    }

    fn row(ui: &mut Ui, entry: &PaletteEntry, index: usize, selected: bool) -> bool {
        let row = PickerRow {
            number: index + 1,
            kind: entry.section,
            title: entry.title,
            detail: entry.cli,
            location: &entry.shortcut,
            tip: entry.unavailable.unwrap_or(entry.cli),
        };
        let palette = theme::palette(ui);
        let detail = theme::secondary(entry.cli).monospace().size(13.);
        if let Some(reason) = entry.unavailable {
            ui.add_enabled_ui(false, |ui| {
                PickerRow {
                    location: &format!("{reason}    {}", entry.shortcut),
                    ..row
                }
                .styled(ui, selected, palette.muted_color(), detail.into())
            });
            false
        } else {
            row.styled(ui, selected, palette.accent_color(), detail.into())
        }
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        launcher: &SessionLauncherState,
        review: Option<&ReviewWindowState>,
    ) -> Option<PaletteAction> {
        let palette = theme::palette_from_ctx(ctx);
        let modal = theme::picker_modal(ctx, "command-palette")
            .frame(
                Frame::window(&ctx.global_style())
                    .inner_margin(20.)
                    .fill(palette.canvas_color()),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 108.).min(694.));
                ui.horizontal(|ui| {
                    ui.label(theme::title("Commands", 21.));
                    ui.label(theme::secondary(if review.is_some() {
                        "Review"
                    } else {
                        "Launcher"
                    }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::new("Close   Esc").frame_when_inactive(false))
                            .clicked()
                        {
                            ui.close();
                        }
                    });
                });
                ui.add_space(4.);
                let entries = ui
                    .horizontal(|ui| {
                        let response = ui.add(
                            PickerList::query_field(ui, &mut self.query)
                                .hint_text("Search commands, shortcuts or CLI names")
                                .desired_width((ui.available_width() - 110.).max(80.))
                                .char_limit(128)
                                .margin(8),
                        );
                        if mem::take(&mut self.focus) {
                            response.request_focus();
                        }
                        if response.changed() {
                            self.list = PickerList::at(0);
                        }
                        let entries =
                            self.matches(launcher, review, &super::keybinding::registry(ctx));
                        let count = entries.len();
                        ui.label(theme::secondary(if count == 1 {
                            "1 result".into()
                        } else {
                            format!("{count} results")
                        }));
                        entries
                    })
                    .inner;
                let height = ctx.viewport_rect().height() - 210.;
                let chosen = ui
                    .scope(|ui| {
                        if entries.is_empty() {
                            ui.add_space(14.);
                            ui.label(theme::secondary(
                                "No commands match. Try an action name or a shortcut.",
                            ));
                            return None;
                        }
                        self.list
                            .show(ui, entries.len(), height, true, |ui, index, selected| {
                                Self::row(ui, &entries[index], index, selected)
                            })
                    })
                    .inner;
                chosen
                    .and_then(|idx| entries.get(idx))
                    .filter(|e| e.unavailable.is_none())
                    .map(|e| e.action)
            });
        if modal.should_close() {
            Some(PaletteAction::Dismiss)
        } else {
            modal.inner
        }
    }
}

#[test]
fn palette_filters_with_the_keyboard_and_ignores_unavailable_actions() {
    use crate::domain::LauncherMode;
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    let ctx = Context::default();
    theme::configure(&ctx);
    let launcher = SessionLauncherState::default();
    let mut palette = CommandPalette::new(String::new());
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let frame = |palette: &mut CommandPalette, events: Vec<Event>| {
        let mut action = None;
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |_| {
                if let Some(chosen) = palette.show(&ctx, &launcher, None) {
                    action = Some(chosen);
                }
            },
        )
        .textures_delta
        .clear();
        action
    };
    assert_eq!(frame(&mut palette, vec![]), None);
    assert_eq!(frame(&mut palette, vec![Event::Text("mode ".into())]), None);
    assert_eq!(
        palette
            .snapshot(&launcher, None, &HotkeyRegistry::default())
            .commands
            .len(),
        4
    );
    assert_eq!(frame(&mut palette, vec![key(Key::ArrowDown)]), None);
    assert_eq!(
        palette
            .snapshot(&launcher, None, &HotkeyRegistry::default())
            .selected_number,
        Some(2)
    );
    assert_eq!(
        frame(&mut palette, vec![key(Key::Enter)]),
        Some(PaletteAction::Mode(LauncherMode::Folders))
    );
    let mut disabled = CommandPalette::new("ctrl+enter".into());
    frame(&mut disabled, vec![]);
    assert_eq!(frame(&mut disabled, vec![key(Key::Enter)]), None);
    assert_eq!(
        frame(&mut disabled, vec![key(Key::Escape)]),
        Some(PaletteAction::Dismiss)
    );
}

#[test]
fn command_palette_consumes_the_full_chord_before_launcher_find() {
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    let ctx = Context::default();
    for (key, modifiers, opens) in [
        (Key::F1, Modifiers::NONE, true),
        (
            Key::P,
            Modifiers::COMMAND | Modifiers::CTRL | Modifiers::SHIFT,
            true,
        ),
        (Key::P, Modifiers::COMMAND | Modifiers::CTRL, false),
    ] {
        ctx.run_ui(
            RawInput {
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..RawInput::default()
            },
            |_| {
                use super::keybinding_table::resolve_events;
                use teamy_git_review::hotkeys::HotkeyContext;
                let (actions, _) =
                    resolve_events(&ctx, &HotkeyRegistry::default(), HotkeyContext::Other);
                assert_eq!(actions.contains(&ActionId::Commands), opens);
                assert_eq!(
                    ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::P)),
                    !opens
                );
            },
        )
        .textures_delta
        .clear();
    }
}
