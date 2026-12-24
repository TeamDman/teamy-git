use super::FolderPicker;
use super::compact_name;
use super::folder_picker::entry;
use super::theme;
use crate::domain::ChoiceAction as Action;
use crate::domain::LauncherPicker as Target;
use crate::window_ipc::ChoiceKind;
use crate::window_ipc::ChoiceRequest;
use eframe::egui::Align;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::FontId;
use eframe::egui::Key;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::PointerButton;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::text::CCursor;
use eframe::egui::text::CCursorRange;
use eframe::egui::vec2;

impl FolderPicker {
    pub fn show(&mut self, ui: &mut Ui, target: Target) -> Option<ChoiceRequest> {
        let compact = theme::compact(ui);
        let jars = self.report.jars.is_some();
        let title = match target {
            Target::Repository => "Choose a repository",
            Target::BaseFolder => "Choose original folder",
            Target::HeadFolder => "Choose updated folder",
            Target::BaseJar => "Choose base JAR",
            Target::HeadJar => "Choose head JAR",
            _ => "Add a workspace folder",
        };
        let mut action = self.shortcuts(ui);
        ui.horizontal(|ui| {
            if ui
                .button("Cancel")
                .on_hover_text("Return without choosing   Esc")
                .clicked()
            {
                action = Some(Action::Dismiss);
            }
            ui.label(theme::title(title, if compact { 20. } else { 24. }));
            #[cfg(windows)]
            if ui
                .button("Windows…")
                .on_hover_text("Browse this folder in the Windows file dialog")
                .clicked()
            {
                action = Some(Action::Native);
            }
            theme::path_tail(ui, &self.report.path, 1);
        });
        ui.add_space(if compact { 2. } else { 10. });
        if self.address(ui, &mut action) {
            return Some(ChoiceRequest {
                path: Some(self.location.clone()),
                ..ChoiceRequest::default()
            });
        }
        if let Some(path) = self.drives(ui) {
            return Some(ChoiceRequest {
                path: Some(path),
                ..ChoiceRequest::default()
            });
        }
        let hint = if jars {
            "Filter JARs and folders"
        } else {
            "Filter folders by name"
        };
        let (changed, keys) = self.list.search(ui, hint);
        if changed {
            self.filter();
        }
        action = keys.or(action);
        self.status(ui);
        let available =
            ui.clip_rect().bottom() - ui.cursor().top() - if compact { 82. } else { 102. };
        if self.rows(ui, available) {
            action = Some(Action::Open);
        }
        ui.add_space(if compact { 2. } else { 8. });
        self.footer(ui, target, &mut action);
        action.map(|action| ChoiceRequest {
            action,
            ..ChoiceRequest::default()
        })
    }

    fn shortcuts(&mut self, ui: &Ui) -> Option<Action> {
        if !ui.is_enabled() {
            return None;
        }
        ui.input_mut(|input| {
            if input.consume_key(Modifiers::COMMAND, Key::F) {
                self.list.focus = true;
            }
            if input.consume_key(Modifiers::NONE, Key::Escape) {
                return Some(Action::Dismiss);
            }
            if input.consume_key(Modifiers::ALT, Key::ArrowLeft) && self.can_go_back() {
                return Some(Action::Back);
            }
            if input.consume_key(Modifiers::ALT, Key::ArrowUp) && self.report.parent.is_some() {
                return Some(Action::Up);
            }
            if input.consume_key(Modifiers::COMMAND, Key::Enter) {
                if self.report.jars.is_none() {
                    return (self.location == self.report.path).then_some(Action::UseCurrent);
                }
                return self.can_choose().then_some(Action::Choose);
            }
            if input.consume_key(Modifiers::SHIFT, Key::Enter) && self.can_choose() {
                return Some(Action::Choose);
            }
            None
        })
    }

    fn drives(&self, ui: &mut Ui) -> Option<String> {
        if self.report.drives.is_empty() {
            return None;
        }
        let mut destination = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.label(theme::secondary("Drives"));
            for root in &self.report.drives {
                let letter = root.trim_end_matches('\\');
                let selected = self
                    .report
                    .path
                    .get(..letter.len())
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(letter));
                if ui
                    .add(Button::selectable(selected, letter).min_size(vec2(36., 28.)))
                    .on_hover_text(format!("Open {root}"))
                    .clicked()
                {
                    destination = Some(root.clone());
                }
            }
        });
        destination
    }

    fn address(&mut self, ui: &mut Ui, action: &mut Option<Action>) -> bool {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            if ui
                .add_enabled(self.can_go_back(), Button::new("←"))
                .on_hover_text("Previous folder   Alt+Left")
                .clicked()
            {
                *action = Some(Action::Back);
            }
            if ui
                .add_enabled(self.report.parent.is_some(), Button::new("↑   Up"))
                .on_hover_text("Parent folder   Alt+Up")
                .clicked()
            {
                *action = Some(Action::Up);
            }
            let edit = TextEdit::singleline(&mut self.location)
                .margin(8)
                .desired_width((ui.available_width() - 54.).max(90.))
                .hint_text("Folder path")
                .show(ui);
            if ui.is_enabled()
                && ui.input_mut(|input| {
                    input.consume_key(Modifiers::COMMAND, Key::L)
                        || input.consume_key(Modifiers::ALT, Key::D)
                })
            {
                self.list.focus = false;
                edit.response.request_focus();
                let mut state = edit.state;
                state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(0),
                    CCursor::new(self.location.chars().count()),
                )));
                state.store(ui.ctx(), edit.response.id);
            }
            let go = ui
                .button("Go")
                .on_hover_text("Edit path with Ctrl+L, then press Enter")
                .clicked();
            go || edit.response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
        })
        .inner
    }

    fn status(&mut self, ui: &mut Ui) {
        let count = self.list.indices.len();
        let caption = if let Some(jars) = self.matching_jars() {
            let folders = count - jars;
            format!(
                "{}    ·    {}",
                plural(jars, "JAR"),
                plural(folders, "folder")
            )
        } else {
            plural(count, "folder")
        };
        ui.horizontal(|ui| {
            ui.label(theme::secondary(caption).size(13.));
            if self.report.git_marker {
                ui.label(
                    theme::secondary("Git folder")
                        .color(theme::palette(ui).accent_color())
                        .size(13.),
                )
                .on_hover_text(
                    "This folder contains a Git marker. Opening a review verifies the repository.",
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(number) = self.list.number() {
                    ui.label(theme::secondary(format!("{number}  /  {count}")).size(13.));
                }
                if !self.list.query.is_empty() && ui.small_button("Clear filter").clicked() {
                    self.list.query.clear();
                    self.filter();
                    self.list.focus = true;
                }
            });
        });
    }

    fn rows(&mut self, ui: &mut Ui, available: f32) -> bool {
        let report = &self.report;
        if self.list.indices.is_empty() {
            ui.allocate_ui(vec2(ui.available_width(), 72.), |ui| {
                ui.add_space(8.);
                let message = match (report.jars.is_some(), self.list.query.trim().is_empty()) {
                    (true, true) => "No JARs or subfolders here",
                    (true, false) => "No matching JARs or folders",
                    (false, true) => "No subfolders here",
                    (false, false) => "No matching folders",
                };
                ui.label(theme::title(message, 16.));
                ui.label(theme::secondary(if self.list.query.is_empty() {
                    if report.jars.is_some() {
                        "Move up one level or enter another path."
                    } else {
                        "Use this folder to include its files, or browse to another path."
                    }
                } else {
                    "Try a different name or clear the filter."
                }));
            });
            return false;
        }
        let palette = theme::palette(ui);
        let clicked = self.list.rows(
            ui,
            ("folder-entries", &report.path),
            available,
            36.,
            |ui, i, selected| {
                let (name, kind) = entry(report, i);
                let (caption, color) = match kind {
                    ChoiceKind::Folder => ("Folder    ›", palette.muted_color()),
                    ChoiceKind::Repository => ("Git    ›", palette.accent_color()),
                    ChoiceKind::Jar => ("JAR", palette.accent_color()),
                    ChoiceKind::PullRequest => {
                        unreachable!("folder listings contain only filesystem entries")
                    }
                };
                let font = FontId::new(15., theme::heading_family());
                let width = ui.available_width()
                    - if kind == ChoiceKind::Folder {
                        120.
                    } else {
                        94.
                    };
                let shown = compact_name::path(ui, name, &font, width);
                let mut row = Button::selectable(
                    selected,
                    (
                        theme::title(shown, 15.),
                        Atom::grow(),
                        theme::secondary(caption).size(13.).color(color),
                    ),
                )
                .truncate()
                .min_size(vec2(ui.available_width(), 36.));
                if selected {
                    row = row.fill(palette.selected_color());
                }
                ui.add(row).on_hover_text(name).clicked()
            },
        );
        clicked.is_some() && ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary))
    }

    fn can_choose(&self) -> bool {
        self.list.current().is_some_and(|i| {
            self.report.jars.is_none() || entry(&self.report, i).1 == ChoiceKind::Jar
        })
    }

    fn footer(&self, ui: &mut Ui, target: Target, action: &mut Option<Action>) {
        let jars = self.report.jars.is_some();
        let narrow = ui.available_width() < 565.;
        let selected = self.list.current().map(|i| entry(&self.report, i));
        let workspace = target == Target::WorkspaceFolder;
        // Keep button positions stable. At a Git root the first row is
        // often a tooling directory such as .github.
        let prefer_here = !jars
            && self.location == self.report.path
            && (selected.is_none()
                || (target == Target::Repository
                    && self.report.git_marker
                    && selected.is_some_and(|(_, kind)| kind == ChoiceKind::Folder)));
        ui.horizontal(|ui| {
            if narrow {
                ui.spacing_mut().button_padding.x = 7.;
                ui.spacing_mut().item_spacing.x = 5.;
            }
            if !jars {
                let label = if workspace {
                    "Add this folder"
                } else {
                    "Use this folder"
                };
                let here = if prefer_here {
                    theme::primary(ui, label, true)
                } else {
                    ui.add_enabled(
                        self.location == self.report.path,
                        Button::new(label).min_size(vec2(146., 40.)),
                    )
                };
                if here
                    .on_hover_text(format!("{}   Ctrl+Enter", self.report.path))
                    .on_disabled_hover_text("Press Go to load the edited path")
                    .clicked()
                {
                    *action = Some(Action::UseCurrent);
                }
            }
            if let Some((name, kind)) = selected {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if jars {
                        "Choose JAR"
                    } else if workspace {
                        "Add selected"
                    } else {
                        "Use selected"
                    };
                    if self.can_choose() {
                        let choose = if prefer_here {
                            ui.add(Button::new(label).min_size(vec2(146., 40.)))
                        } else {
                            theme::primary(ui, label, true)
                        };
                        if choose
                            .on_hover_text(format!("{name}   Shift+Enter"))
                            .clicked()
                        {
                            *action = Some(Action::Choose);
                        }
                    }
                    if kind != ChoiceKind::Jar {
                        let open = if jars {
                            theme::primary(ui, "Open folder", true)
                        } else {
                            ui.button("Open folder")
                        };
                        if open
                            .on_hover_text("Browse the selected folder   Enter")
                            .clicked()
                        {
                            *action = Some(Action::Open);
                        }
                    }
                });
            }
        });
        let hint = if narrow {
            "↑ ↓  Move     Enter  Open     Alt+↑  Up     Esc  Cancel"
        } else if jars {
            "↑ ↓  Move     Enter  Open or choose     Alt+↑  Up     Ctrl+L  Path     Esc  Cancel"
        } else {
            "↑ ↓  Move     Enter  Open     Shift+Enter  Use selected     Ctrl+Enter  Use this folder"
        };
        ui.label(theme::secondary(hint).size(13.));
    }
}

fn plural(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    use std::fs;
    use tempfile::TempDir;

    fn key(key: Key, modifiers: Modifiers) -> Vec<Event> {
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]
    }

    fn frame(
        ctx: &Context,
        picker: &mut FolderPicker,
        events: Vec<Event>,
        enabled: bool,
    ) -> Option<ChoiceRequest> {
        let mut request = None;
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |ui| {
                if !enabled {
                    ui.disable();
                }
                if let Some(next) = picker.show(ui, Target::BaseFolder) {
                    request = Some(next);
                }
            },
        )
        .textures_delta
        .clear();
        request
    }

    #[test]
    fn folder_keyboard_keeps_the_query_live_and_distinguishes_use_from_browse() {
        let temp = TempDir::new().unwrap();
        for name in ["build-1.20", "build-1.21", "elsewhere"] {
            fs::create_dir(temp.path().join(name)).unwrap();
        }
        let ctx = Context::default();
        theme::configure(&ctx);
        let mut picker = FolderPicker::load(temp.path(), false).unwrap();
        let draw = |picker: &mut FolderPicker, events| frame(&ctx, picker, events, true);
        draw(&mut picker, vec![]);
        draw(&mut picker, vec![Event::Text("BUILD_".into())]);
        assert_eq!(picker.snapshot().match_count, 2);
        draw(&mut picker, key(Key::ArrowDown, Modifiers::NONE));
        assert_eq!(picker.snapshot().selected_number, Some(2));
        draw(&mut picker, vec![Event::Text("1".into())]);
        assert_eq!(picker.list.query, "BUILD_1");
        draw(&mut picker, key(Key::End, Modifiers::COMMAND));
        assert_eq!(picker.snapshot().selected.unwrap().key, "build-1.21");
        let enter = |picker: &mut FolderPicker, mods| draw(picker, key(Key::Enter, mods)).unwrap();
        assert_eq!(enter(&mut picker, Modifiers::SHIFT).action, Action::Choose);
        assert_eq!(
            enter(&mut picker, Modifiers::COMMAND).action,
            Action::UseCurrent
        );
        let open = enter(&mut picker, Modifiers::NONE);
        assert_eq!(open.action, Action::Open);
        picker.apply(open).unwrap();
        draw(&mut picker, vec![]);
        assert_eq!(draw(&mut picker, key(Key::Enter, Modifiers::NONE)), None);
        let previous = draw(&mut picker, key(Key::ArrowLeft, Modifiers::ALT)).unwrap();
        assert_eq!(previous.action, Action::Back);
        picker.apply(previous).unwrap();
        assert_eq!(picker.list.query, "BUILD_1");
        assert_eq!(picker.snapshot().selected_number, Some(2));
        assert_eq!(
            frame(&ctx, &mut picker, key(Key::Escape, Modifiers::NONE), false),
            None
        );
        let cancel = draw(&mut picker, key(Key::Escape, Modifiers::NONE)).unwrap();
        assert_eq!(cancel.action, Action::Dismiss);
    }

    #[test]
    fn location_and_filter_shortcuts_send_text_to_the_correct_field() {
        let temp = TempDir::new().unwrap();
        fs::create_dir(temp.path().join("next")).unwrap();
        let ctx = Context::default();
        theme::configure(&ctx);
        let mut picker = FolderPicker::load(temp.path(), false).unwrap();
        let mut draw = |events| frame(&ctx, &mut picker, events, true);
        draw(vec![]);
        draw(key(Key::L, Modifiers::COMMAND));
        draw(vec![Event::Text("next".into())]);
        let request = draw(key(Key::Enter, Modifiers::NONE)).unwrap();
        assert_eq!(request.path.as_deref(), Some("next"));
        assert_eq!(request.action, Action::Current);
        draw(key(Key::F, Modifiers::COMMAND));
        draw(vec![Event::Text("filter".into())]);
        assert_eq!(picker.location, "next");
        assert_eq!(picker.list.query, "filter");
        picker.apply(request).unwrap();
        assert!(picker.report.path.ends_with("next"));
        assert_eq!(picker.list.query, "");
    }
}
