use super::PickerList;
use super::PickerRow;
use super::RevisionPicker;
use super::SessionLauncherState;
use super::revision_picker::RevisionPage;
use super::revision_picker::RevisionRow;
use super::theme;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::domain::RevisionKind as Kind;
use crate::domain::RevisionPickerAction as Action;
use crate::window_ipc::RevisionPickerRequest;
use chrono::DateTime;
use eframe::egui::Align;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::FocusDirection;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::PointerButton;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use eframe::egui::text::CCursor;
use eframe::egui::text::CCursorRange;
use eframe::egui::vec2;

const CATEGORIES: [(Kind, &str, Key); 5] = [
    (Kind::All, "All", Key::Num1),
    (Kind::Commit, "Commits", Key::Num2),
    (Kind::Branch, "Branches", Key::Num3),
    (Kind::Tag, "Tags", Key::Num4),
    (Kind::Remote, "Remotes", Key::Num5),
];

fn short_ref(name: &str) -> &str {
    name.strip_prefix("refs/heads/")
        .or_else(|| name.strip_prefix("refs/remotes/"))
        .or_else(|| name.strip_prefix("refs/tags/"))
        .unwrap_or(name)
}

impl RevisionPicker {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        target: LauncherPicker,
        form: &SessionLauncherState,
    ) -> Option<RevisionPickerRequest> {
        let mut action = None;
        let base = target == LauncherPicker::BaseRevision;
        let side = if base { "base" } else { "head" };
        let compact = theme::compact(ui);
        let history = self.previous.is_some();
        let page = &mut self.page;
        ui.horizontal(|ui| {
            if ui
                .button("←   Back")
                .on_hover_text(if history {
                    "Return to revisions   Esc"
                } else {
                    "Back to new review   Esc"
                })
                .clicked()
            {
                action = Some(Action::Back);
            }
            ui.label(theme::title(
                format!("Choose {side} revision"),
                if compact { 20. } else { 24. },
            ));
            theme::path_tail(ui, &page.report.repo_path, 1);
        });
        ui.add_space(if compact { 2. } else { 10. });
        let id = ui.make_persistent_id("revision-query");
        let keys = ui.is_enabled()
            && (self.focus || ui.memory(|m| m.has_focus(id) || m.focused().is_none()));
        if keys {
            action = page.keys(ui, history).or(action);
        }
        let field = PickerList::query_field(ui, &mut page.query)
            .id(id)
            .margin(9)
            .desired_width(f32::INFINITY)
            .hint_text(if history {
                "Filter by message, author or commit ID"
            } else {
                "Filter by name, message, author or commit ID"
            })
            .show(ui);
        let search = field.response;
        if self.focus && ui.is_enabled() {
            search.request_focus();
            let mut state = field.state;
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(
                    page.query.chars().count(),
                ))));
            state.store(ui.ctx(), search.id);
            self.focus = false;
        }
        if search.changed() {
            page.filter();
        }
        if page.categories(ui, history) {
            search.request_focus();
        }
        ui.add_space(if compact { 2. } else { 6. });
        let available =
            (ui.clip_rect().bottom() - ui.cursor().top() - if compact { 80. } else { 104. })
                .max(PickerRow::HEIGHT);
        if let Some(index) = page.rows(ui, available) {
            if page.selected == index
                && ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary))
            {
                action = Some(Action::Choose);
            }
            page.selected = index;
            search.request_focus();
        }
        ui.add_space(4.);
        page.footer(ui, form, side, &mut action);
        if !compact {
            let help = if history {
                "↑ ↓  Move     Enter  Choose     Esc  Back to revisions"
            } else {
                "↑ ↓  Move     Enter  Choose     Esc  Back     Ctrl+1–5  Filter by type"
            };
            ui.label(theme::secondary(help).size(13.));
        }
        action.map(|action| RevisionPickerRequest {
            action,
            ..RevisionPickerRequest::default()
        })
    }
}

impl RevisionPage {
    fn keys(&mut self, ui: &Ui, history: bool) -> Option<Action> {
        if ui.input(|i| i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowDown)) {
            ui.memory_mut(|m| m.move_focus(FocusDirection::None));
        }
        ui.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::Escape)
                || i.consume_key(Modifiers::ALT, Key::ArrowLeft)
            {
                return Some(Action::Back);
            }
            if !history {
                for (kind, _, key) in CATEGORIES {
                    if i.consume_key(Modifiers::COMMAND, key) {
                        self.kind = kind;
                        self.filter();
                        return None;
                    }
                }
            }
            if i.consume_key(Modifiers::COMMAND, Key::PageDown) && self.can_load_more() {
                return Some(Action::Older);
            }
            for (key, step) in [
                (Key::PageDown, Action::PageDown),
                (Key::PageUp, Action::PageUp),
                (Key::ArrowDown, Action::Next),
                (Key::ArrowUp, Action::Previous),
            ] {
                if i.consume_key(Modifiers::NONE, key) {
                    self.navigate(step);
                }
            }
            if i.consume_key(Modifiers::COMMAND, Key::Home) {
                self.navigate(Action::First);
            }
            if i.consume_key(Modifiers::COMMAND, Key::End) {
                self.navigate(Action::Last);
            }
            if i.consume_key(Modifiers::NONE, Key::Enter) && self.current().is_some() {
                return Some(Action::Choose);
            }
            if i.consume_key(Modifiers::ALT, Key::ArrowRight)
                && matches!(self.current(), Some(RevisionRow::Reference(_)))
            {
                return Some(Action::History);
            }

            None
        })
    }

    fn categories(&mut self, ui: &mut Ui, history: bool) -> bool {
        let mut changed = false;
        let narrow = ui.available_width() < 590.;
        ui.horizontal(|ui| {
            if narrow {
                ui.spacing_mut().button_padding.x = 7.;
                ui.spacing_mut().item_spacing.x = 3.;
            }
            if history {
                ui.label(theme::secondary("History of"));
                ui.add(
                    Label::new(
                        theme::title(short_ref(&self.from), 15.)
                            .color(theme::palette(ui).accent_color()),
                    )
                    .truncate(),
                )
                .on_hover_text(&self.from);
            } else {
                for (idx, (kind, title, _)) in CATEGORIES.into_iter().enumerate() {
                    if ui
                        .selectable_label(self.kind == kind, title)
                        .on_hover_text(format!("{title}   Ctrl+{}", idx + 1))
                        .clicked()
                    {
                        self.kind = kind;
                        self.filter();
                        changed = true;
                    }
                }
            }
            if ui.available_width() >= 65. {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let total = self.matches.len();
                    let pos = self.selected.saturating_add(1).min(total);
                    ui.label(theme::secondary(format!("{pos} / {total}")).size(13.));
                });
            }
        });
        changed
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Virtual rows are positioned in egui points and the visible page has at least one row"
    )]
    fn rows(&mut self, ui: &mut Ui, height: f32) -> Option<usize> {
        let row_height = if self.kind.includes(Kind::Commit) {
            PickerRow::HEIGHT
        } else {
            36.
        };
        let pitch = row_height + 3.;
        let capacity = ((height + 3.) / pitch).floor().max(1.) as usize;
        if self.rows_per_page != capacity {
            self.rows_per_page = capacity;
            self.reveal = true;
        }
        let slots = capacity.min(self.matches.len().max(2));
        let height = slots as f32 * pitch - 3.;
        let mut chosen = None;
        let mut area = ScrollArea::vertical()
            .id_salt(("revision-list", &self.report.repo_path, &self.from))
            .animated(false)
            .min_scrolled_height(height)
            .max_height(height)
            .auto_shrink([false, false]);
        if self.reveal {
            let first = self
                .selected
                .saturating_sub(slots / 2)
                .min(self.matches.len().saturating_sub(slots));
            area = area.vertical_scroll_offset(first as f32 * pitch);
            self.reveal = false;
        }
        if self.matches.is_empty() {
            ui.allocate_ui(vec2(ui.available_width(), height), |ui| {
                ui.add_space(10.);
                ui.label(theme::title("No matching revisions", 16.));
                if self.can_load_more() {
                    ui.label(theme::secondary(format!(
                        "Searched {} commits. Load older commits to continue.",
                        self.report.commits.len()
                    )));
                } else {
                    ui.label(theme::secondary("Try another name or change the filter."));
                }
            });
            return None;
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 3.;
            area.show_rows(ui, row_height, self.matches.len(), |ui, rows| {
                for i in rows {
                    if self.row(ui, i, row_height) {
                        chosen = Some(i);
                    }
                }
            });
        });
        chosen
    }

    fn row(&self, ui: &mut Ui, index: usize, height: f32) -> bool {
        let selected = index == self.selected;
        match self.matches[index] {
            RevisionRow::Commit(i) => {
                let commit = &self.report.commits[i];
                let date = DateTime::from_timestamp(commit.committed_at, 0)
                    .map_or_else(String::new, |t| t.format("%Y-%m-%d").to_string());
                PickerRow {
                    number: index + 1,
                    kind: &commit.id.as_str()[..8],
                    title: &commit.subject,
                    detail: &commit.author,
                    location: &date,
                    tip: &format!(
                        "{}\n{}   {} UTC\n{}",
                        commit.id, commit.author, date, commit.subject
                    ),
                }
                .show(ui, selected)
            }
            RevisionRow::Reference(i) => {
                let full = &self.report.references[i];
                let name = short_ref(full);
                let kind = match Kind::reference(full) {
                    Kind::Tag => "Tag",
                    Kind::Remote => "Remote",
                    _ if self.report.branch.as_deref() == Some(name) => "Current branch",
                    _ => "Branch",
                };
                let palette = theme::palette(ui);
                let mut button = Button::selectable(
                    selected,
                    (
                        theme::title(name, 15.),
                        Atom::grow(),
                        theme::secondary(kind)
                            .size(13.)
                            .color(palette.accent_color()),
                    ),
                )
                .min_size(vec2(ui.available_width(), height))
                .truncate();
                if selected {
                    button = button.fill(palette.selected_color());
                }
                ui.add(button).on_hover_text(full).clicked()
            }
        }
    }

    fn footer(
        &self,
        ui: &mut Ui,
        form: &SessionLauncherState,
        side: &str,
        action: &mut Option<Action>,
    ) {
        ui.horizontal(|ui| {
            if ui.available_width() < 550. {
                ui.spacing_mut().item_spacing.x = 6.;
                ui.spacing_mut().button_padding.x = 8.;
            }
            if self.can_load_more()
                && ui
                    .button("Load older")
                    .on_hover_text("Load 25 older commits   Ctrl+Page Down")
                    .clicked()
            {
                *action = Some(Action::Older);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::primary(ui, &format!("Use as {side}"), self.current().is_some())
                    .on_hover_text("Use the selected revision   Enter")
                    .clicked()
                {
                    *action = Some(Action::Choose);
                }
                match self.current() {
                    Some(RevisionRow::Reference(_)) => {
                        if ui
                            .button("Browse history")
                            .on_hover_text("See first-parent history   Alt+Right")
                            .clicked()
                        {
                            *action = Some(Action::History);
                        }
                    }
                    Some(RevisionRow::Commit(i)) if form.mode == LauncherMode::Commits => {
                        let has_parent = self.first_parent(i).is_some();
                        let enabled = has_parent
                            && form.merge_base.trim().is_empty()
                            && form.pr_number.trim().is_empty();
                        if ui
                            .add_enabled(enabled, Button::new("Just this commit"))
                            .on_hover_text(
                                "Set the base to the first parent and the head to this commit",
                            )
                            .on_disabled_hover_text(if has_parent {
                                "Clear the PR number and merge base first"
                            } else {
                                "No first parent in the local history"
                            })
                            .clicked()
                        {
                            *action = Some(Action::Single);
                        }
                    }
                    _ => {}
                }
            });
        });
    }
}

#[test]
fn revision_search_and_navigation_use_the_focused_field() {
    use crate::operations::RepoInspectReport;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::RawInput;

    let ctx = Context::default();
    theme::configure(&ctx);
    let report = RepoInspectReport {
        repo_path: "repository".into(),
        references: vec![
            "refs/heads/main".into(),
            "refs/heads/release".into(),
            "refs/tags/release".into(),
        ],
        branch: Some("main".into()),
        commits: Vec::new(),
        next: None,
    };
    let mut picker = RevisionPicker::new(report);
    let form = SessionLauncherState::default();
    let frame = |picker: &mut RevisionPicker, events: Vec<Event>, enabled: bool| {
        let mut output = None;
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |ui| {
                if !enabled {
                    ui.disable();
                }
                if let Some(req) = picker.show(ui, LauncherPicker::BaseRevision, &form) {
                    output = Some(req.action);
                }
            },
        )
        .textures_delta
        .clear();
        output
    };
    let key = |key, modifiers| {
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]
    };
    let plain = |k| key(k, Modifiers::NONE);
    frame(&mut picker, vec![], true);
    frame(&mut picker, vec![Event::Text("rel".into())], true);
    assert_eq!(picker.page.matches.len(), 2);
    frame(&mut picker, plain(Key::ArrowDown), true);
    assert_eq!(picker.page.selected, 1);
    assert_eq!(
        frame(&mut picker, plain(Key::Enter), true),
        Some(Action::Choose)
    );
    assert_eq!(
        frame(&mut picker, key(Key::ArrowRight, Modifiers::ALT), true),
        Some(Action::History)
    );
    frame(&mut picker, key(Key::Num4, Modifiers::COMMAND), true);
    assert_eq!(picker.page.kind, Kind::Tag);
    assert_eq!(picker.page.selected, 0);
    assert_eq!(picker.page.matches.len(), 1);
    frame(&mut picker, vec![Event::Text("ease".into())], true);
    assert_eq!(picker.page.query, "release");
    assert_eq!(frame(&mut picker, plain(Key::Escape), false), None);
    picker.focus = true;
    frame(&mut picker, vec![], true);
    assert_eq!(
        frame(&mut picker, plain(Key::Escape), true),
        Some(Action::Back)
    );
}
