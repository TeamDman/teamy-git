use super::PaletteAction;
use super::PaletteEntry;
use super::PickerList;
use super::PickerRow;
use super::ReviewWindowState;
use super::SessionLauncherState;
use super::theme;
use crate::window_ipc::CommandPaletteSnapshot;
use eframe::egui::Align;
use eframe::egui::Align2;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::mem;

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

    pub fn shortcut(ctx: &Context) -> bool {
        ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::F1)
                || i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::P)
        })
    }

    pub fn button(ui: &mut Ui, compact: bool) -> bool {
        let text = if compact { "F1" } else { "Commands   F1" };
        ui.add(Button::new(theme::secondary(text).size(13.)).frame_when_inactive(false))
            .on_hover_text("Commands, shortcuts and CLI equivalents   F1 or Ctrl+Shift+P")
            .clicked()
    }

    fn matches(
        &self,
        launcher: &SessionLauncherState,
        review: Option<&ReviewWindowState>,
    ) -> Vec<PaletteEntry> {
        let mut all = review.map_or_else(|| PaletteEntry::launcher(launcher), PaletteEntry::review);
        let words = self.query.to_ascii_lowercase();
        all.retain(|entry| entry.matches(&words));
        all
    }

    pub fn snapshot(
        &self,
        launcher: &SessionLauncherState,
        review: Option<&ReviewWindowState>,
    ) -> CommandPaletteSnapshot {
        let entries = self.matches(launcher, review);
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
            location: entry.shortcut,
            tip: entry.unavailable.unwrap_or(entry.cli),
        };
        let detail = theme::secondary(entry.cli).monospace().size(13.);
        if let Some(reason) = entry.unavailable {
            ui.add_enabled_ui(false, |ui| {
                PickerRow {
                    location: &format!("{reason}    {}", entry.shortcut),
                    ..row
                }
                .styled(ui, selected, theme::MUTED, detail.into())
            });
            false
        } else {
            row.styled(ui, selected, theme::ACCENT, detail.into())
        }
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        launcher: &SessionLauncherState,
        review: Option<&ReviewWindowState>,
    ) -> Option<PaletteAction> {
        // Keep the query still as the result list shrinks.
        let offset = ((ctx.viewport_rect().height() - 594.) * 0.42).clamp(24., 105.);
        let mut palette = theme::modal("command-palette");
        palette.area = palette.area.anchor(Align2::CENTER_TOP, vec2(0., offset));
        let modal = palette
            .frame(
                Frame::window(&ctx.global_style())
                    .inner_margin(20.)
                    .fill(theme::CANVAS),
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
                            TextEdit::singleline(&mut self.query)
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
                        let entries = self.matches(launcher, review);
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
                                "No commands match. Try a shortcut like Ctrl+P.",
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
    assert_eq!(palette.snapshot(&launcher, None).commands.len(), 4);
    assert_eq!(frame(&mut palette, vec![key(Key::ArrowDown)]), None);
    assert_eq!(palette.snapshot(&launcher, None).selected_number, Some(2));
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
                assert_eq!(CommandPalette::shortcut(&ctx), opens);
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
