use super::PickerList;
use super::ReviewIcon;
use super::ReviewWindowState;
use super::theme;
use crate::domain::DiffSide;
use crate::domain::FileChangeKind;
use crate::domain::PinnedEntry;
use crate::domain::PinnedEntryKind;
use crate::operations::FilesBrowseReport;
use crate::operations::FilesPreviewReport;
use crate::window_ipc::BrowseAction as Action;
use crate::window_ipc::BrowseSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::FontId;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::RichText;
use eframe::egui::Sense;
use eframe::egui::TextFormat;
use eframe::egui::Ui;
use eframe::egui::WidgetInfo;
use eframe::egui::WidgetType;
use eframe::egui::text::CCursorRange;
use eframe::egui::text::LayoutJob;
use eframe::egui::vec2;
use std::collections::HashMap;
use std::mem;

#[derive(Debug)]
pub(super) struct TreeBrowser {
    pub report: FilesBrowseReport,
    changes: Vec<Option<FileChangeKind>>,
    query: String,
    focus: bool,
    list: PickerList,
    pub error: Option<String>,
}

impl TreeBrowser {
    pub fn new(report: FilesBrowseReport) -> Self {
        Self {
            query: report.query.clone(),
            changes: vec![None; report.entries.len()],
            report,
            focus: true,
            list: PickerList::at(0),
            error: None,
        }
    }

    pub fn annotate(&mut self, state: &ReviewWindowState) {
        // The review list is sorted by new paths. Match just this page to
        // the paths belonging to the chosen tree, including old rename paths.
        let page: HashMap<_, _> = self
            .report
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.kind != PinnedEntryKind::Directory)
            .map(|(i, entry)| (&entry.path, i))
            .collect();
        self.changes.fill(None);
        for file in &state.files {
            if let Some(path) = file.path_on(self.report.side)
                && let Some(index) = page.get(path)
            {
                self.changes[*index] = Some(file.change_kind);
            }
        }
    }

    pub fn shows(&self, preview: &FilesPreviewReport) -> bool {
        self.report.side == preview.side
            && self.report.commit == preview.commit
            && self
                .report
                .entries
                .get(self.list.selected)
                .is_some_and(|e| e.path == preview.path)
    }

    pub fn snapshot(&self) -> BrowseSnapshot {
        let r = &self.report;
        let editing = self.query != r.query;
        let selected = r.entries.get(self.list.selected).filter(|_| !editing);
        BrowseSnapshot {
            side: r.side,
            commit: Some(r.commit.clone()),
            query: self.query.clone(),
            selected_change: selected.and_then(|_| self.changes[self.list.selected]),
            directory: r.directory.clone(),
            recursive: r.recursive,
            changed_paths_only: r.changed_paths_only,
            offset: r.offset,
            match_count: r.match_count,
            visible_count: if editing { 0 } else { r.entries.len() },
            selected_number: selected.map(|e| e.number),
            selected_path: selected.map(|e| e.path.clone()),
            selected_kind: selected.map(|e| e.kind),
        }
    }

    pub fn current(&self, state: &ReviewWindowState) -> bool {
        self.report.commit == *state.session.comparison.commit(self.report.side)
            && self.report.head == state.session.comparison.head
            && self.report.session_id == state.session.session_id
    }

    pub fn page(&self, forward: bool) -> Option<usize> {
        let r = &self.report;
        PickerList::page(r.offset, r.limit, r.match_count, forward)
    }

    pub fn resume(&mut self) {
        self.list = PickerList::at(self.list.selected);
        self.focus = true;
        self.error = None;
        self.query.clone_from(&self.report.query);
    }

    pub fn select(&mut self, number: usize) -> Option<&PinnedEntry> {
        if self.query != self.report.query {
            return None;
        }
        let index = number.checked_sub(1)?.checked_sub(self.report.offset)?;
        let entry = self.report.entries.get(index)?;
        self.list = PickerList::at(index);
        Some(entry)
    }

    pub fn show(&mut self, ctx: &Context, state: &ReviewWindowState) -> Option<Action> {
        if !self.current(state) {
            return Some(Action::Dismiss);
        }
        let palette = theme::palette_from_ctx(ctx);
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(18.)
            .fill(palette.canvas_color());
        let modal = theme::picker_modal(ctx, "browse-head")
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 96.).min(780.));
                let switch = self.header(ui);
                let navigation = self.path(ui);
                let search = self.search(ui);
                if let Some(error) = &self.error {
                    ui.colored_label(palette.warning_color(), error);
                }
                let page = self.summary(ui);
                let pick = self.results(ui, state);
                switch.or(navigation).or(search).or(page).or(pick)
            });
        if modal.should_close() {
            Some(Action::Dismiss)
        } else {
            modal.inner
        }
    }

    fn header(&self, ui: &mut Ui) -> Option<Action> {
        let mut side = self.report.side;
        ui.horizontal(|ui| {
            ui.label(theme::title("Browse pinned files", 21.));
            ui.separator();
            ui.selectable_value(&mut side, DiffSide::Base, "Base")
                .on_hover_text("Browse the merge base using this folder and search");
            ui.selectable_value(&mut side, DiffSide::Head, "Head")
                .on_hover_text("Browse the head using this folder and search");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new("Close   Esc").frame_when_inactive(false))
                    .clicked()
                {
                    ui.close();
                }
                ui.label(theme::secondary(self.report.commit.short()).monospace())
                    .on_hover_text(self.report.commit.as_str());
                if self.report.changed_paths_only {
                    ui.label(theme::secondary("Changes only"))
                        .on_hover_text("This snapshot contains only changed paths.");
                }
            });
        });
        (side != self.report.side).then(|| Action::List {
            side,
            directory: self.report.directory.clone(),
            query: self.query.clone(),
            recursive: self.report.recursive && self.report.query.is_empty(),
            offset: 0,
        })
    }

    fn path(&self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        let dir = self.report.directory.as_ref();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(dir.is_some(), Button::new("↑   Up"))
                .clicked()
            {
                action = Some(Action::Parent);
            }
            if ui.button("Root").clicked() {
                action = Some(Action::directory(None, self.report.side));
            }
            if let Some(path) = dir {
                ui.label(theme::secondary("/"));
                ui.add(Label::new(theme::title(path.as_str(), 15.)).truncate())
                    .on_hover_text(path.as_str());
            }
        });
        action
    }

    fn search(&mut self, ui: &mut Ui) -> Option<Action> {
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        let submit = ui
            .horizontal(|ui| {
                let field = PickerList::query_field(ui, &mut self.query)
                    .margin(8)
                    .char_limit(1024)
                    .hint_text("Search names and paths in this folder and its subfolders")
                    .desired_width(ui.available_width() - 134.)
                    .show(ui);
                if mem::take(&mut self.focus) {
                    field.response.request_focus();
                    let mut state = field.state;
                    state
                        .cursor
                        .set_char_range(Some(CCursorRange::select_all(&field.galley)));
                    state.store(ui.ctx(), field.response.id);
                }
                if field.response.changed() {
                    self.error = None;
                }
                ui.add(Button::new("Search").min_size(vec2(102., 34.)))
                    .clicked()
                    || (enter && field.response.lost_focus() && self.query != self.report.query)
            })
            .inner;
        submit.then(|| {
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            Action::List {
                side: self.report.side,
                directory: self.report.directory.clone(),
                query: self.query.clone(),
                recursive: false,
                offset: 0,
            }
        })
    }

    fn summary(&self, ui: &mut Ui) -> Option<Action> {
        let result = &self.report;
        if self.query != result.query {
            ui.label(theme::secondary(
                "Press Enter to search. Clear the field and press Enter for this folder.",
            ));
            return None;
        }
        let mut page = None;
        ui.horizontal(|ui| {
            let count = result.match_count;
            let first = result.entries.first().map_or(0, |e| e.number);
            let last = result.entries.last().map_or(0, |e| e.number);
            let noun = if result.recursive {
                "matching files"
            } else {
                "entries"
            };
            let summary = if count == 0 {
                "No matches".to_owned()
            } else if result.offset > 0 || last < count {
                format!("{first}–{last} of {count} {noun}")
            } else if count == 1 {
                "1 result".to_owned()
            } else {
                format!("{count} {noun}")
            };
            ui.label(theme::secondary(summary));
            if result.skipped > 0 {
                ui.label(theme::secondary(format!("·   {} skipped", result.skipped)))
                    .on_hover_text("Links, submodules and unsupported paths");
            }
            if result.offset > 0 || count > result.limit {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (forward, label) in [(true, "Next  →"), (false, "←  Previous")] {
                        if ui
                            .add_enabled(self.page(forward).is_some(), Button::new(label))
                            .clicked()
                        {
                            page = Some(Action::Page { forward });
                        }
                    }
                });
            }
        });
        page
    }

    fn entry(
        ui: &mut Ui,
        entry: &PinnedEntry,
        selected: bool,
        change: Option<FileChangeKind>,
        recursive: bool,
    ) -> bool {
        let palette = theme::palette(ui);
        let folder = entry.kind == PinnedEntryKind::Directory;
        let (icon, color) = if folder {
            (ReviewIcon::Folder, palette.accent_color())
        } else {
            (ReviewIcon::File, palette.muted_color())
        };
        let mut frame = Frame::new()
            .corner_radius(4)
            .inner_margin(Margin::symmetric(9, 0))
            .begin(ui);
        let row = &mut frame.content_ui;
        row.set_width(row.available_width());
        row.horizontal(|ui| {
            ui.set_height(32.);
            ui.label(
                RichText::new(format!("{:>3}", entry.number))
                    .color(palette.muted_color())
                    .monospace()
                    .size(12.),
            );
            icon.inline(ui, 17., color);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if folder {
                    ui.label(theme::secondary("→"));
                } else if let Some(kind) = change {
                    let (status, tint) = match kind {
                        FileChangeKind::Added => ("Added", palette.added_color()),
                        FileChangeKind::Modified => ("Modified", palette.warning_color()),
                        FileChangeKind::Renamed => ("Renamed", palette.accent_color()),
                        FileChangeKind::Deleted => ("Deleted", palette.error_color()),
                    };
                    ui.label(RichText::new(status).color(tint).size(13.));
                } else if entry.kind == PinnedEntryKind::Executable {
                    ui.label(theme::secondary("Executable"));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let mut job = LayoutJob::default();
                    job.append(
                        entry.path.file_name(),
                        0.,
                        TextFormat::simple(FontId::proportional(15.), palette.text_color()),
                    );
                    if recursive && let Some((parent, _)) = entry.path.as_str().rsplit_once('/') {
                        job.append(
                            parent,
                            12.,
                            TextFormat::simple(FontId::proportional(13.), palette.muted_color()),
                        );
                    }
                    ui.add(Label::new(job).selectable(false).truncate());
                });
            });
        });
        let response = frame.allocate_space(ui).interact(Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::Button,
                ui.is_enabled(),
                selected,
                entry.path.as_str(),
            )
        });
        frame.frame.fill = if response.hovered() || response.has_focus() {
            palette.hover_color()
        } else if selected {
            palette.selected_color()
        } else {
            palette.surface_color()
        };
        frame.paint(ui);
        response
            .on_hover_text(format!("{}\n{}", entry.path, entry.object_id))
            .clicked()
    }

    fn results(&mut self, ui: &mut Ui, state: &ReviewWindowState) -> Option<Action> {
        if self.query != self.report.query {
            return None;
        }
        let entries = &self.report.entries;
        if entries.is_empty() {
            if ui.button("Show folder").clicked() {
                return Some(Action::directory(
                    self.report.directory.clone(),
                    self.report.side,
                ));
            }
            return None;
        }
        let height =
            ui.ctx().viewport_rect().height() - if self.error.is_some() { 315. } else { 245. };
        let picked = self.list.show_with_height(
            ui,
            entries.len(),
            height,
            32.,
            true,
            |ui, i, selected| {
                Self::entry(
                    ui,
                    &entries[i],
                    selected,
                    self.changes[i],
                    self.report.recursive,
                )
            },
        )?;
        Some(Action::Pick {
            number: entries[picked].number,
            expected_view_revision: state.view.view_revision,
        })
    }
}
