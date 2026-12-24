use super::LauncherAction as Action;
use super::theme;
use crate::domain::LauncherPicker as Picker;
use crate::operations::RepoListOperation;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::path::Path;
use std::path::PathBuf;
use teamy_cancellation::CancellationToken;

#[derive(Clone, Debug)]
pub(super) struct ProjectPicker {
    paths: Vec<String>,
    workspace: bool,
    last_query: String,
    matches: Vec<usize>,
    selected: usize,
    focus: bool,
}

impl ProjectPicker {
    pub fn load(roots: Vec<PathBuf>) -> eyre::Result<Self> {
        let workspace = !roots.is_empty();
        let paths = CancellationToken::new()
            .with_scope(|scope| RepoListOperation::execute(roots, "", &scope))?;
        Ok(Self {
            workspace,
            matches: (0..paths.len()).collect(),
            paths,
            last_query: String::new(),
            selected: 0,
            focus: true,
        })
    }

    pub fn count(&self, query: &str) -> usize {
        if self.last_query == query {
            return self.matches.len();
        }
        let predicate = RepoListOperation::predicate(query);
        self.paths.iter().filter(|p| predicate(p)).count()
    }

    fn refresh(&mut self, query: &str) {
        let predicate = RepoListOperation::predicate(query);
        self.matches = (0..self.paths.len())
            .filter(|i| predicate(&self.paths[*i]))
            .collect();
        self.selected = 0;
        query.clone_into(&mut self.last_query);
    }

    fn sources(&self, ui: &mut Ui, has_workspace: bool, action: &mut Option<Action>) {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    has_workspace,
                    Button::selectable(self.workspace, "Workspace"),
                )
                .on_disabled_hover_text("Add a workspace folder first")
                .clicked()
                && !self.workspace
            {
                *action = Some(Action::Pick(Picker::Workspace));
            }
            if ui
                .selectable_label(!self.workspace, "This PC")
                .on_hover_text("Search the published Teamy MFT index")
                .clicked()
                && self.workspace
            {
                *action = Some(Action::Pick(Picker::Projects));
            }
            ui.label(theme::secondary(if self.workspace {
                "From saved folders"
            } else {
                "Indexed paths can be stale"
            }));
        });
        ui.add_space(8.);
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        query: &mut String,
        has_workspace: bool,
        action: &mut Option<Action>,
    ) -> Option<String> {
        self.sources(ui, has_workspace, action);
        let search = ui.add_sized(
            [ui.available_width(), 38.],
            TextEdit::singleline(query)
                .margin(9)
                .hint_text("Find by name or path"),
        );
        if self.focus {
            self.focus = false;
            search.request_focus();
        }
        let reset = &self.last_query != query;
        if reset {
            self.refresh(query);
        }
        ui.add_space(5.);
        ui.label(
            theme::secondary(format!(
                "{} of {} repositories     ↑ ↓  Move     Enter  Choose",
                self.matches.len(),
                self.paths.len()
            ))
            .size(13.),
        );
        if self.matches.is_empty() {
            ui.add_space(8.);
            ui.label(theme::secondary(
                "No matching repositories. Try another folder or search term.",
            ));
            return None;
        }
        let old = self.selected;
        if search.has_focus() {
            if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                self.selected = (self.selected + 1).min(self.matches.len() - 1);
            }
            if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                self.selected = self.selected.saturating_sub(1);
            }
        }
        if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            return Some(self.paths[self.matches[self.selected]].clone());
        }
        self.rows(ui, reset || old != self.selected)
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Scroll offsets are measured in logical pixels"
    )]
    fn rows(&self, ui: &mut Ui, reveal: bool) -> Option<String> {
        let available = (ui.clip_rect().bottom() - ui.cursor().top() - 18.).max(100.);
        let mut selected = None;
        let mut area = ScrollArea::vertical()
            .id_salt(("project-list", self.workspace))
            .max_height(available)
            .auto_shrink([false, true]);
        let height = 38.;
        if reveal {
            let pitch = height + ui.spacing().item_spacing.y;
            area = area.vertical_scroll_offset(
                ((self.selected as f32 + 0.5) * pitch - available / 2.).max(0.),
            );
        }
        let text_color = theme::palette(ui).text_color();
        area.show_rows(ui, height, self.matches.len(), |ui, rows| {
            for i in rows {
                let value = &self.paths[self.matches[i]];
                let path = Path::new(value);
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or(value);
                let parent = path.parent().and_then(Path::to_str).unwrap_or("");
                let button = Button::selectable(
                    self.selected == i,
                    (
                        RichText::new(name).strong().color(text_color),
                        Atom::grow(),
                        theme::secondary(parent).size(13.),
                    ),
                )
                .min_size(vec2(ui.available_width(), height))
                .truncate();
                if ui.add(button).on_hover_text(value).clicked() {
                    selected = Some(value.clone());
                }
            }
        });
        selected
    }
}
