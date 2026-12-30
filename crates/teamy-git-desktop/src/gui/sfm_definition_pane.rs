use super::AttachedReviewSession;
use super::ReviewWindowState;
use super::sfm_definition::CallerVersion;
use super::sfm_definition::SfmCandidates;
use super::sfm_definition::SfmPreview;
use super::sfm_definition::SfmQuery;
use super::sfm_definition::is_sfm_java_source_path;
use super::source_view::source_job;
use super::theme;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::window_ipc::SfmDefinitionCandidateSnapshot;
use crate::window_ipc::SfmDefinitionSnapshot;
use eframe::egui::Button;
use eframe::egui::ComboBox;
use eframe::egui::Context;
use eframe::egui::CursorIcon;
use eframe::egui::Frame;
use eframe::egui::Id;
use eframe::egui::Label;
use eframe::egui::Margin;
use eframe::egui::Memory;
use eframe::egui::Panel;
use eframe::egui::Rect;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Sense;
use eframe::egui::Stroke;
use eframe::egui::TextBuffer;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::UiBuilder;
use std::iter;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::TryRecvError;
use std::sync::mpsc::{self};
use std::thread;
use std::time::Duration;
use std::time::Instant;
use teamy_git_symbols::identifier_part;
use teamy_git_symbols::symbol_at;

#[derive(Debug, Default)]
struct Lookup {
    pinned: bool,
    kept: bool,
    back: Vec<SfmQuery>,
    forward: Vec<SfmQuery>,
    requested: Option<(SfmQuery, Instant)>,
    pending: Option<(SfmQuery, Receiver<Result<SfmCandidates, String>>)>,
    result: Option<Result<Arc<SfmCandidates>, String>>,
    selected: Option<usize>,
    preview: Option<Result<SfmPreview, String>>,
    preview_job: Option<Receiver<Result<SfmPreview, String>>>,
    rebuild_job: Option<Receiver<Result<(), String>>>,
    rebuild_status: Option<String>,
    confirm_rebuild: Option<SfmQuery>,
    cursor: Option<(Id, usize, usize)>,
}

// Like Cloud Terrastodon's PortalTabs, a pane points to a stable tab ID;
// the split never copies a tab's cursor, async lookup, or selection state.
#[derive(Debug, Default)]
pub(super) struct SfmDefinitionPane {
    pub(super) open: bool,
    follow: Lookup,
    tabs: Vec<(u64, Lookup)>,
    active: u64,
    comparison: Option<u64>,
    side_by_side: bool,
    split_ratio: Option<f32>,
    next: u64,
}

impl SfmDefinitionPane {
    fn get_mut(&mut self, id: u64) -> &mut Lookup {
        self.tabs
            .iter_mut()
            .find(|(tab, _)| *tab == id)
            .map_or(&mut self.follow, |(_, tab)| tab)
    }

    pub(super) fn snapshot(&self) -> Option<SfmDefinitionSnapshot> {
        if !self.open {
            return None;
        }
        Some(
            self.tabs
                .iter()
                .find(|(tab, _)| *tab == self.active)
                .map_or(&self.follow, |(_, tab)| tab)
                .snapshot(
                    self.active,
                    self.comparison.filter(|tab| *tab != self.active),
                ),
        )
    }

    pub(super) fn choose(&mut self, number: usize, ctx: &Context) -> Result<(), String> {
        self.get_mut(self.active).choose(number, ctx)
    }

    pub(super) fn start_rebuild(&mut self, ctx: &Context) -> Result<(), String> {
        self.get_mut(self.active).start_rebuild(ctx)
    }

    pub(super) fn follow_from_preview(
        &mut self,
        tab: u64,
        path: &RepoRelativePath,
        line: usize,
        column: usize,
        split: bool,
    ) -> Result<(), String> {
        if !self.open || self.active != tab {
            return Err("The active definition tab changed; inspect window show again.".into());
        }
        let current = self.get_mut(tab);
        let preview = current
            .preview
            .as_ref()
            .and_then(|value| value.as_ref().ok())
            .ok_or("Open a definition preview first")?;
        if preview.path != path.as_str() {
            return Err("The displayed definition file changed; inspect window show again.".into());
        }
        let row = preview
            .lines
            .iter()
            .position(|item| item.head_line == Some(line))
            .ok_or("Line is outside the definition preview")?;
        let query = current
            .preview_query(row, column.checked_sub(1).ok_or("Columns start at one")?)
            .ok_or("Put the column on an identifier in the definition preview")?;
        if split {
            self.open_tab(query)?;
            if self.active != tab {
                self.get_mut(tab).kept = true;
                self.comparison = Some(tab);
            }
        } else {
            self.visit_from(tab, query)?;
        }
        Ok(())
    }

    fn visit_from(&mut self, origin: u64, query: SfmQuery) -> Result<(), String> {
        if let Some((id, _)) = self.tabs.iter().find(|(_, tab)| {
            tab.requested
                .as_ref()
                .is_some_and(|(prior, _)| prior == &query)
        }) {
            self.select_tab(*id);
            return Ok(());
        }
        if origin != 0 && !self.get_mut(origin).kept && self.get_mut(origin).rebuild_job.is_none() {
            let tab = self.get_mut(origin);
            if let Some((prior, _)) = tab.requested.take() {
                if tab.back.len() == 64 {
                    tab.back.remove(0);
                }
                tab.back.push(prior);
            }
            tab.forward.clear();
            tab.load(query);
            self.select_tab(origin);
            return Ok(());
        }
        self.open_tab(query)
    }

    fn select_tab(&mut self, id: u64) {
        if self.comparison == Some(id) && self.active != id {
            self.comparison = Some(self.active);
        }
        self.active = id;
    }

    fn open_tab(&mut self, query: SfmQuery) -> Result<(), String> {
        if let Some((id, _)) = self.tabs.iter().find(|(_, tab)| {
            tab.requested
                .as_ref()
                .is_some_and(|(prior, _)| prior == &query)
        }) {
            self.select_tab(*id);
            return Ok(());
        }
        if self.tabs.len() >= 16 {
            return Err("Close a definition tab before opening another.".into());
        }
        self.next += 1;
        self.active = self.next;
        self.tabs.push((
            self.active,
            Lookup {
                pinned: true,
                requested: Some((query, Instant::now())),
                ..Lookup::default()
            },
        ));
        Ok(())
    }

    fn close_tab(&mut self, id: u64) {
        self.tabs.retain(|(tab, _)| *tab != id);
        if self.comparison == Some(id) {
            self.comparison = None;
        }
        if self.active == id {
            self.active = self
                .comparison
                .take()
                .unwrap_or_else(|| self.tabs.last().map_or(0, |(id, _)| *id));
        }
    }

    pub(super) fn has_focused_preview(&self, ctx: &Context) -> bool {
        if !self.open {
            return false;
        }
        let Some(focused) = ctx.memory(Memory::focused) else {
            return false;
        };
        [Some(self.active), self.comparison]
            .into_iter()
            .flatten()
            .any(|tab_id| {
                self.tabs
                    .iter()
                    .find(|(tab, _)| *tab == tab_id)
                    .map_or(&self.follow, |(_, tab)| tab)
                    .cursor
                    .is_some_and(|(id, _, _)| id == focused)
            })
    }

    pub(super) fn navigate_focused(&mut self, ctx: &Context, forward: bool) -> bool {
        if !self.open {
            return false;
        }
        let Some(focused) = ctx.memory(Memory::focused) else {
            return false;
        };
        for tab_id in [Some(self.active), self.comparison].into_iter().flatten() {
            let tab = self.get_mut(tab_id);
            if tab.cursor.is_some_and(|(id, _, _)| id == focused) {
                tab.history(forward);
                return true;
            }
        }
        false
    }

    pub(super) fn jump_from_preview(&mut self, ctx: &Context) -> Option<Result<(), String>> {
        if !self.open {
            return None;
        }
        let focused = ctx.memory(Memory::focused)?;
        let (origin, target) = [Some(self.active), self.comparison]
            .into_iter()
            .flatten()
            .find_map(|tab_id| {
                let tab = self.get_mut(tab_id);
                let (id, line, col) = tab.cursor?;
                if id != focused {
                    return None;
                }
                Some((tab_id, tab.preview_query(line, col)))
            })?;
        Some(
            target
                .ok_or("Put the caret on an identifier in the definition.".into())
                .and_then(|query| self.visit_from(origin, query)),
        )
    }
}

fn start_job<T: Send + 'static>(
    name: &str,
    ctx: &Context,
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<Receiver<Result<T, String>>, String> {
    let (sender, receiver) = mpsc::sync_channel(1);
    let repaint = ctx.clone();
    thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = sender.send(task());
            repaint.request_repaint();
        })
        .map_err(|error| error.to_string())?;
    Ok(receiver)
}

fn received<T>(job: &mut Option<Receiver<Result<T, String>>>) -> Option<Result<T, String>> {
    let result = match job.as_ref()?.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Err("SFM worker stopped".into()),
    };
    *job = None;
    Some(result)
}

impl ReviewWindowState {
    pub(super) fn sfm_definition_available(&self) -> bool {
        self.view
            .selected_file
            .as_ref()
            .is_some_and(|file| is_sfm_java_source_path(&self.session.source, file))
    }

    fn sfm_query(&self) -> Option<SfmQuery> {
        if !self.sfm_definition_available() {
            return None;
        }
        let position = self.source_position()?;
        let side = position.side?;
        let column = position.column?;
        let (file, line) = self.call_site(side)?;
        let diff = self.document.as_ref()?.source_diff.as_ref()?;
        let text = &diff.lines.get(self.navigator.row?)?.text;
        let symbol = symbol_at(text, column.checked_sub(1)?)?;
        if !symbol.chars().all(identifier_part) {
            return None;
        }
        Some(SfmQuery {
            source: self.session.source.clone(),
            side,
            file: file.clone(),
            version: CallerVersion::Pinned(self.current_file()?.blob_id(side)?.clone()),
            line,
            column,
            symbol,
        })
    }
}

impl Lookup {
    fn snapshot(&self, tab: u64, split_tab: Option<u64>) -> SfmDefinitionSnapshot {
        let query = self.requested.as_ref().map(|(q, _)| q);
        let candidates = self
            .result
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .map_or_else(Vec::new, |result| {
                result
                    .rows()
                    .enumerate()
                    .map(|(index, (signature, path, line, candidate_only))| {
                        SfmDefinitionCandidateSnapshot {
                            number: index + 1,
                            signature,
                            path,
                            line,
                            candidate_only,
                        }
                    })
                    .collect()
            });
        let preview = self
            .preview
            .as_ref()
            .and_then(|result| result.as_ref().ok());
        SfmDefinitionSnapshot {
            tab,
            split_tab,
            kept: self.kept,
            pinned: self.pinned,
            side: query.map(|q| q.side),
            symbol: query.map(|q| q.symbol.clone()),
            path: preview.map(|p| p.path.clone()),
            line: preview.map(|p| p.declaration_line),
            candidate_only: preview.is_some_and(|p| p.candidate_only),
            problem: self
                .preview
                .as_ref()
                .and_then(|r| r.as_ref().err())
                .or_else(|| self.result.as_ref().and_then(|r| r.as_ref().err()))
                .cloned(),
            candidates,
            selected: self.selected,
            rebuilding: self.rebuild_job.is_some(),
            rebuild_status: self.rebuild_status.clone(),
        }
    }

    fn load(&mut self, query: SfmQuery) {
        self.pending = None;
        self.requested = Some((query, Instant::now()));
        self.confirm_rebuild = None;
        self.rebuild_status = None;
        self.clear_result();
    }

    fn history(&mut self, forward: bool) {
        if self.rebuild_job.is_some() {
            return;
        }
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        if let Some(next) = from.pop() {
            if let Some((prior, _)) = self.requested.take() {
                to.push(prior);
            }
            self.load(next);
        }
    }

    fn clear_result(&mut self) {
        self.result = None;
        self.selected = None;
        self.cursor = None;
        self.preview = None;
        self.preview_job = None;
    }

    pub(super) fn choose(&mut self, number: usize, ctx: &Context) -> Result<(), String> {
        let candidates = self
            .result
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .ok_or("No SFM declarations to choose from")?;
        let index = number
            .checked_sub(1)
            .filter(|&index| index < candidates.len())
            .ok_or("Invalid SFM declaration number")?;
        let candidates = Arc::clone(candidates);
        let job = start_job("sfm-definition-preview", ctx, move || {
            candidates.preview(index).map_err(|error| {
                let detail = format!("{error:#}");
                tracing::warn!(error = %detail, "SFM definition preview failed");
                detail
            })
        })?;
        self.pinned = true;
        self.selected = Some(number);
        self.cursor = None;
        self.preview = None;
        self.preview_job = Some(job);
        Ok(())
    }

    pub(super) fn start_rebuild(&mut self, ctx: &Context) -> Result<(), String> {
        if self.rebuild_job.is_some() {
            return Err("An SFM index rebuild is already running".into());
        }
        let request = self
            .requested
            .as_ref()
            .map(|(q, _)| q.clone())
            .ok_or("Open a definition on the projection side to rebuild")?;
        let job = start_job("sfm-index-rebuild", ctx, move || {
            request.rebuild_index().map_err(|error| {
                let detail = format!("{error:#}");
                tracing::warn!(error = %detail, "SFM index rebuild failed");
                detail
            })
        })?;
        self.confirm_rebuild = None;
        self.rebuild_status = Some("Rebuilding the index for this side…".into());
        self.rebuild_job = Some(job);
        self.pinned = true;
        self.pending = None;
        self.clear_result();
        Ok(())
    }

    fn preview_query(&self, row: usize, column: usize) -> Option<SfmQuery> {
        let preview = self.preview.as_ref()?.as_ref().ok()?;
        let (origin, _) = self.requested.as_ref()?;
        let line = preview.lines.get(row)?;
        let symbol = symbol_at(&line.text, column)?;
        if !symbol.chars().all(identifier_part) {
            return None;
        }
        Some(SfmQuery {
            source: origin.source.clone(),
            side: origin.side,
            file: RepoRelativePath::parse(&preview.path).ok()?,
            version: CallerVersion::Live(preview.source_hash.clone()),
            line: line.head_line?,
            column: column.checked_add(1)?,
            symbol,
        })
    }

    fn track(&mut self, query: Option<SfmQuery>, ctx: &Context) {
        if let Some(result) = received(&mut self.rebuild_job) {
            match result {
                Ok(()) => {
                    self.rebuild_status = Some("Index rebuilt. Retrying the lookup…".into());
                }
                Err(error) => {
                    self.rebuild_status = None;
                    self.result = Some(Err(error));
                }
            }
        }
        if self.rebuild_job.is_some() {
            return;
        }
        let now = Instant::now();
        if !self.pinned && query.as_ref() != self.requested.as_ref().map(|(q, _)| q) {
            self.requested = query.map(|q| (q, now));
            self.confirm_rebuild = None;
            self.clear_result();
        }
        if let Some(result) = received(&mut self.preview_job) {
            self.preview = Some(result);
        }
        if let Some((_, receiver)) = &self.pending {
            match receiver.try_recv() {
                Err(TryRecvError::Empty) => return,
                result => {
                    if let Some((finished, _)) = self.pending.take()
                        && Some(&finished) == self.requested.as_ref().map(|(q, _)| q)
                    {
                        let result =
                            result.unwrap_or_else(|_| Err("SFM lookup worker stopped".into()));
                        let unique = result.as_ref().is_ok_and(|r| r.len() == 1);
                        self.result = Some(result.map(Arc::new));
                        if unique {
                            let pinned = self.pinned;
                            if let Err(error) = self.choose(1, ctx) {
                                self.preview = Some(Err(error));
                            }
                            self.pinned = pinned;
                        }
                        if self.rebuild_status.as_deref()
                            == Some("Index rebuilt. Retrying the lookup…")
                        {
                            self.rebuild_status = Some("Index rebuilt; lookup refreshed.".into());
                        }
                    }
                }
            }
        }
        let Some((query, since)) = &self.requested else {
            return;
        };
        if self.result.is_some() {
            return;
        }
        let debounce = Duration::from_millis(350);
        if !self.pinned && now.duration_since(*since) < debounce {
            ctx.request_repaint_after(debounce.saturating_sub(now.duration_since(*since)));
            return;
        }
        let request = query.clone();
        match start_job("sfm-definition", ctx, move || {
            request.resolve().map_err(|error| {
                let detail = format!("{error:#}");
                tracing::warn!(
                    symbol = %request.symbol,
                    file = %request.file,
                    line = request.line,
                    column = request.column,
                    error = %detail,
                    "SFM definition lookup failed"
                );
                detail
            })
        }) {
            Ok(receiver) => self.pending = Some((query.clone(), receiver)),
            Err(error) => self.result = Some(Err(error)),
        }
    }
}

fn side_label(side: DiffSide) -> &'static str {
    match side {
        DiffSide::Base => "Base",
        DiffSide::Head => "Candidate",
    }
}

fn show_sfm_error(ui: &mut Ui, id: u64, heading: &str, error: &str) {
    let palette = theme::palette(ui);
    Frame::new()
        .fill(palette.removed_fill_color())
        .stroke(Stroke::new(1., palette.error_color()))
        .corner_radius(6.)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(heading).strong().color(palette.error_color()));
                if ui
                    .small_button("Copy")
                    .on_hover_text("Copy the full error details")
                    .clicked()
                {
                    ui.ctx().copy_text(error.to_owned());
                }
            });
            ui.add_space(4.);
            ScrollArea::vertical()
                .id_salt(("sfm-error", id, heading))
                .max_height(260.)
                .show(ui, |ui| {
                    ui.add(Label::new(RichText::new(error).color(palette.text_color())).wrap());
                });
        });
}

impl AttachedReviewSession {
    pub(super) fn pin_sfm_definition(&mut self) -> bool {
        let Some(query) = self.state.sfm_query() else {
            return false;
        };
        let pane = &mut self.sfm_definition;
        pane.open = true;
        if let Err(error) = pane.visit_from(pane.active, query) {
            let tab = pane.get_mut(pane.active);
            tab.result = Some(Err(error));
        }
        true
    }

    pub(super) fn show_sfm_definition(&mut self, ui: &mut Ui, notice: &mut Option<String>) {
        let pane = &mut self.sfm_definition;
        if !pane.open {
            return;
        }
        if pane.active == 0 || pane.comparison == Some(0) || pane.follow.rebuild_job.is_some() {
            pane.follow.track(self.state.sfm_query(), ui.ctx());
        }
        for (_, tab) in &mut pane.tabs {
            tab.track(None, ui.ctx());
        }
        if ui.available_width() < 530. {
            if notice.is_none()
                && let Some(problem) = pane.snapshot().and_then(|snap| snap.problem)
            {
                let first_line = problem.lines().next().unwrap_or(&problem);
                *notice = Some(format!(
                    "SFM definition failed (widen window to see full pane): {first_line}"
                ));
            }
            return;
        }
        Panel::right("sfm-definition")
            .resizable(true)
            .default_size(350.)
            .show(ui, |ui| {
                show_pane_header(pane, ui);
                show_pane_tabs(pane, ui);
                ui.separator();
                if let Some((origin, query)) = show_pane_body(pane, ui)
                    && let Err(error) = pane.visit_from(origin, query)
                {
                    *notice = Some(error);
                }
            });
    }
}

fn show_pane_header(pane: &mut SfmDefinitionPane, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.strong("Definitions");
        ui.menu_button("Actions", |ui| {
            let active = pane.get_mut(pane.active);
            if let Some((query, _)) = &active.requested
                && ui
                    .add_enabled(
                        active.rebuild_job.is_none(),
                        Button::new("Rebuild SFM index…"),
                    )
                    .clicked()
            {
                active.confirm_rebuild = Some(query.clone());
                ui.close();
            }
            if pane.active == 0
                && pane.follow.pinned
                && pane.follow.rebuild_job.is_none()
                && ui.button("Resume following diff").clicked()
            {
                pane.follow.pinned = false;
                ui.close();
            }
            if pane.comparison.is_some() {
                if ui
                    .button(if pane.side_by_side {
                        "Stack panes"
                    } else {
                        "Place panes side by side"
                    })
                    .clicked()
                {
                    pane.side_by_side = !pane.side_by_side;
                    pane.split_ratio = None;
                    ui.close();
                }
                if ui.button("Close split").clicked() {
                    pane.comparison = None;
                    ui.close();
                }
            } else if pane.active != 0 && ui.button("Split with Follow").clicked() {
                pane.comparison = Some(0);
                ui.close();
            }
            if ui.button("Hide definitions").clicked() {
                pane.open = false;
                ui.close();
            }
        })
        .response
        .on_hover_text("Definition actions");
    });
}

fn show_pane_tabs(pane: &mut SfmDefinitionPane, ui: &mut Ui) {
    let mut close = None;
    let mut select = None;
    let mut keep = None;
    let mut split = None;
    ScrollArea::horizontal()
        .id_salt("definition-tabs")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(pane.active == 0, "Follow")
                    .on_hover_text("Follow the diff caret")
                    .clicked()
                {
                    select = Some(0);
                }
                for (id, tab) in &pane.tabs {
                    let caption = tab
                        .requested
                        .as_ref()
                        .map_or("Definition", |(q, _)| q.symbol.as_str());
                    let caption = RichText::new(caption);
                    let caption = if tab.kept { caption } else { caption.italics() };
                    let response = ui
                        .selectable_label(pane.active == *id, caption)
                        .on_hover_text(
                            tab.requested.as_ref().map_or_else(String::new, |(q, _)| {
                                format!("{} · {}:{}", side_label(q.side), q.file, q.line)
                            }),
                        );
                    response.context_menu(|ui| {
                        if !tab.kept && ui.button("Keep open").clicked() {
                            keep = Some(*id);
                            ui.close();
                        }
                        if pane.active != *id {
                            for (caption, side_by_side) in
                                [("Split below", false), ("Split right", true)]
                            {
                                if ui.button(caption).clicked() {
                                    split = Some((*id, side_by_side));
                                    ui.close();
                                }
                            }
                        }
                        if ui.button("Close tab").clicked() {
                            close = Some(*id);
                            ui.close();
                        }
                    });
                    if response.double_clicked() {
                        keep = Some(*id);
                    }
                    if response.clicked() {
                        select = Some(*id);
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text("Close definition tab")
                        .clicked()
                    {
                        close = Some(*id);
                    }
                }
            });
        });
    if let Some(id) = select {
        pane.select_tab(id);
    }
    if let Some(id) = keep {
        pane.get_mut(id).kept = true;
    }
    if let Some((id, axes)) = split {
        pane.get_mut(id).kept = true;
        if pane.active != 0 {
            pane.get_mut(pane.active).kept = true;
        }
        pane.comparison = Some(id);
        pane.side_by_side = axes;
        pane.split_ratio = None;
    }
    if let Some(id) = close {
        pane.close_tab(id);
    }
}

fn show_pane_body(pane: &mut SfmDefinitionPane, ui: &mut Ui) -> Option<(u64, SfmQuery)> {
    let active = pane.active;
    if let Some(other) = pane.comparison.filter(|id| *id != active) {
        let bounds = ui.available_rect_before_wrap();
        let (first, bar, second) =
            split_rects(bounds, pane.side_by_side, pane.split_ratio.unwrap_or(0.5));
        let divider = ui
            .interact(bar, ui.id().with("definition-divider"), Sense::drag())
            .on_hover_cursor(if pane.side_by_side {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::ResizeVertical
            });
        if divider.dragged()
            && let Some(pointer) = divider.interact_pointer_pos()
        {
            let ratio = if pane.side_by_side {
                (pointer.x - bounds.left()) / bounds.width().max(1.)
            } else {
                (pointer.y - bounds.top()) / bounds.height().max(1.)
            };
            pane.split_ratio = Some(ratio.clamp(0.15, 0.85));
        }
        ui.painter()
            .rect_filled(bar.shrink(2.), 0., theme::palette(ui).muted_color());
        let mut draw = |id, rect| {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(("definition-split-pane", id))
                    .max_rect(rect),
            );
            child.set_clip_rect(child.clip_rect().intersect(rect));
            pane.get_mut(id)
                .show(&mut child, id)
                .map(|query| (id, query))
        };
        let a = draw(active, first);
        let b = draw(other, second);
        ui.advance_cursor_after_rect(bounds);
        b.or(a)
    } else {
        pane.get_mut(active)
            .show(ui, active)
            .map(|query| (active, query))
    }
}

// Compute pane rectangles independently of the tabs they render.
fn split_rects(bounds: Rect, across: bool, ratio: f32) -> (Rect, Rect, Rect) {
    let size = if across {
        bounds.width()
    } else {
        bounds.height()
    }
    .max(0.);
    let gap = size.min(8.);
    let start = (size - gap) * ratio.clamp(0.15, 0.85);
    let mut a = bounds;
    let mut handle = bounds;
    let mut b = bounds;
    if across {
        let x = bounds.left() + start;
        a.set_right(x);
        handle.set_left(x);
        handle.set_right(x + gap);
        b.set_left(x + gap);
    } else {
        let y = bounds.top() + start;
        a.set_bottom(y);
        handle.set_top(y);
        handle.set_bottom(y + gap);
        b.set_top(y + gap);
    }
    (a, handle, b)
}

impl Lookup {
    fn show(&mut self, ui: &mut Ui, id: u64) -> Option<SfmQuery> {
        self.show_history_bar(ui);
        self.show_header_and_rebuild_confirm(ui);
        if let Some(status) = &self.rebuild_status {
            ui.weak(status);
        }
        self.show_candidates_picker(ui, id);
        let jump = match &self.preview {
            Some(Ok(preview)) => show_preview_code(ui, id, preview, &mut self.cursor),
            Some(Err(error)) => {
                show_sfm_error(ui, id, "SFM definition preview failed", error);
                None
            }
            None if self.preview_job.is_some() => {
                ui.label("Loading source…");
                None
            }
            None if self.rebuild_job.is_some() => None,
            None => {
                match &self.result {
                    Some(Err(error)) => {
                        show_sfm_error(ui, id, "SFM definition lookup failed", error);
                    }
                    Some(Ok(_)) => {}
                    None if self.requested.is_some() => {
                        ui.label("Looking up the SFM symbol…");
                    }
                    None => {
                        ui.label("Put the caret on a Java symbol in the diff.");
                    }
                }
                None
            }
        };
        jump.and_then(|(row, col)| self.preview_query(row, col))
    }

    fn show_history_bar(&mut self, ui: &mut Ui) {
        if self.back.is_empty() && self.forward.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            let ready = self.rebuild_job.is_none();
            if ui
                .add_enabled(ready && !self.back.is_empty(), Button::new("←"))
                .on_hover_text("Previous definition in this tab")
                .clicked()
            {
                self.history(false);
            }
            if ui
                .add_enabled(ready && !self.forward.is_empty(), Button::new("→"))
                .on_hover_text("Next definition in this tab")
                .clicked()
            {
                self.history(true);
            }
        });
    }

    fn show_header_and_rebuild_confirm(&mut self, ui: &mut Ui) {
        let Some((query, _)) = &self.requested else {
            return;
        };
        let side = side_label(query.side);
        ui.horizontal(|ui| {
            let label = self
                .preview
                .as_ref()
                .and_then(|p| p.as_ref().ok())
                .map_or_else(
                    || query.symbol.clone(),
                    |p| {
                        format!(
                            "{}:{}",
                            p.path.rsplit('/').next().unwrap_or(&p.path),
                            p.declaration_line
                        )
                    },
                );
            let response = ui.label(RichText::new(label).strong());
            if let Some(Ok(preview)) = &self.preview {
                response.on_hover_text(&preview.path);
            }
            ui.weak(format!("{side} · Live source"));
        });
        if self.confirm_rebuild.as_ref() == Some(query) {
            ui.label(format!(
                "Rebuild the {side} index? SFM may download dependency sources."
            ));
            ui.horizontal(|ui| {
                if ui.button("Rebuild").clicked()
                    && let Err(error) = self.start_rebuild(ui.ctx())
                {
                    self.rebuild_status = None;
                    self.result = Some(Err(error));
                }
                if ui.button("Cancel").clicked() {
                    self.confirm_rebuild = None;
                }
            });
        }
    }

    fn show_candidates_picker(&mut self, ui: &mut Ui, id: u64) {
        let Some(Ok(candidates)) = &self.result else {
            return;
        };
        if candidates.len() <= 1 {
            return;
        }
        let mut chosen = None;
        let caption = self.selected.map_or_else(
            || format!("Choose a declaration ({})", candidates.len()),
            |number| format!("Declaration {number} of {}", candidates.len()),
        );
        ComboBox::from_id_salt(("sfm-declarations", id))
            .selected_text(caption)
            .show_ui(ui, |ui| {
                for (index, (name, path, line, uncertain)) in candidates.rows().enumerate() {
                    let number = index + 1;
                    let file = path.rsplit('/').next().unwrap_or(&path);
                    let mark = if uncertain { " · candidate" } else { "" };
                    if ui
                        .selectable_label(
                            self.selected == Some(number),
                            format!("{file}:{line}{mark}"),
                        )
                        .on_hover_text(format!("{name}\n{path}"))
                        .clicked()
                    {
                        chosen = Some(number);
                    }
                }
            });
        if let Some(number) = chosen
            && let Err(error) = self.choose(number, ui.ctx())
        {
            self.preview = Some(Err(error));
        }
    }
}

fn show_preview_code(
    ui: &mut Ui,
    id: u64,
    preview: &SfmPreview,
    cursor_slot: &mut Option<(Id, usize, usize)>,
) -> Option<(usize, usize)> {
    if preview.candidate_only {
        ui.weak("Candidate, not verified by type");
    }
    let palette = theme::palette(ui);
    let mut jump = None;
    ScrollArea::both()
        .id_salt(("sfm-preview", id, &preview.path, preview.declaration_line))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (row, line) in preview.lines.iter().enumerate() {
                ui.push_id(row, |ui| {
                    ui.horizontal(|ui| {
                        let number = preview.first_line + u64::try_from(row).unwrap_or_default();
                        let gutter = RichText::new(format!("{number:>4}"))
                            .monospace()
                            .color(palette.muted_color());
                        ui.label(if number == preview.declaration_line {
                            gutter.strong().color(palette.text_color())
                        } else {
                            gutter
                        });
                        let mut code = line.text.as_str();
                        let mut layouter = |ui: &Ui, _: &dyn TextBuffer, _: f32| {
                            let size = super::content_zoom::size(ui, false);
                            ui.fonts_mut(|fonts| {
                                fonts.layout_job(source_job(line, iter::empty(), &palette, size))
                            })
                        };
                        let output = TextEdit::singleline(&mut code)
                            .id(ui.make_persistent_id("definition-code"))
                            .frame(Frame::NONE)
                            .margin(0)
                            .clip_text(false)
                            .desired_width(f32::INFINITY)
                            .layouter(&mut layouter)
                            .show(ui);
                        if output.response.has_focus() {
                            super::keybinding::observe_read_only(ui, output.response.id);
                        }
                        if output.response.has_focus()
                            && let Some(cursor) = output.cursor_range
                        {
                            *cursor_slot = Some((output.response.id, row, cursor.primary.index.0));
                        }
                        if output.response.clicked()
                            && ui.input(|i| i.modifiers.command)
                            && let Some(pos) = output.response.interact_pointer_pos()
                        {
                            jump = Some((
                                row,
                                output
                                    .galley
                                    .cursor_from_pos(pos - output.galley_pos)
                                    .index
                                    .0,
                            ));
                        }
                    })
                });
            }
        });
    jump
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::DiffLine;
    use crate::domain::LineEnding;
    use crate::domain::ReviewSource;
    use eframe::egui::Pos2;
    use eframe::egui::vec2;
    use std::slice;

    fn query(side: DiffSide, symbol: &str) -> SfmQuery {
        SfmQuery {
            source: ReviewSource {
                repo_path: "fixture".into(),
                remote_url: None,
                pr_number: None,
                folders: None,
                jars: None,
            },
            side,
            file: RepoRelativePath::parse("src/test/java/Origin.java").unwrap(),
            version: CallerVersion::Live("origin hash".into()),
            line: 9,
            column: 2,
            symbol: symbol.into(),
        }
    }

    #[test]
    fn preview_navigation_reuses_the_tab_until_kept_and_ignores_the_diff_side() {
        let mut pane = SfmDefinitionPane::default();
        let caller = query(DiffSide::Base, "caller");
        let nested = query(DiffSide::Base, "nested");
        pane.open_tab(caller.clone()).unwrap();
        let id = pane.active;
        let (sender, receiver) = mpsc::sync_channel(1);
        pane.get_mut(id).pending = Some((caller.clone(), receiver));
        pane.visit_from(id, nested.clone()).unwrap();
        assert_eq!(pane.active, id);
        assert_eq!(pane.tabs.len(), 1);
        assert!(sender.send(Err("stale report".into())).is_err());
        assert_eq!(pane.get_mut(id).back, slice::from_ref(&caller));
        pane.get_mut(id).history(false);
        assert_eq!(pane.get_mut(id).requested.as_ref().unwrap().0, caller);
        pane.get_mut(id).history(true);
        assert_eq!(pane.get_mut(id).requested.as_ref().unwrap().0, nested);

        pane.get_mut(id).kept = true;
        let other = query(DiffSide::Head, "other");
        pane.open_tab(other).unwrap();
        let unrelated = pane.active;
        pane.comparison = Some(id);
        pane.visit_from(id, query(DiffSide::Base, "third")).unwrap();
        assert_ne!(pane.active, id);
        assert_ne!(pane.active, unrelated);
        assert_eq!(pane.comparison, Some(id));
        assert_eq!(pane.get_mut(id).requested.as_ref().unwrap().0, nested);
        assert_eq!(
            pane.get_mut(pane.active).requested.as_ref().unwrap().0.side,
            DiffSide::Base
        );
    }

    #[test]
    fn split_geometry_has_two_non_overlapping_panes_on_either_axis() {
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(640., 320.));
        let (left, divider, right) = split_rects(bounds, true, 0.65);
        assert_eq!(left.right(), divider.left());
        assert_eq!(divider.right(), right.left());
        assert!(left.width() > right.width());
        let (top, divider, bottom) = split_rects(bounds, false, 0.25);
        assert_eq!(top.bottom(), divider.top());
        assert_eq!(divider.bottom(), bottom.top());
        assert!(top.height() < bottom.height());
    }

    #[test]
    fn following_a_definition_retains_side_source_and_character_coordinates() {
        let origin = query(DiffSide::Base, "outer");
        let text = "/* 🌱 */ inner();";
        let tab = Lookup {
            requested: Some((origin.clone(), Instant::now())),
            preview: Some(Ok(SfmPreview {
                path: "src/main/java/Target.java".into(),
                first_line: 52,
                declaration_line: 54,
                candidate_only: false,
                source_hash: "target hash".into(),
                lines: vec![DiffLine {
                    base_line: None,
                    head_line: Some(52),
                    base_bytes: None,
                    head_bytes: None,
                    text: text.into(),
                    ending: LineEnding::Lf,
                    base_ending: None,
                    syntax: Vec::new(),
                    inline: None,
                }],
            })),
            ..Lookup::default()
        };
        let col = text.chars().position(|c| c == 'i').unwrap() + 2;
        let nested = tab.preview_query(0, col).unwrap();
        assert_eq!(nested.symbol, "inner");
        assert_eq!((nested.line, nested.column), (52, col + 1));
        assert_eq!(nested.file.as_str(), "src/main/java/Target.java");
        assert_eq!(nested.side, DiffSide::Base);
        assert_eq!(nested.source, origin.source);
        assert_eq!(nested.version, CallerVersion::Live("target hash".into()));

        let mut pane = SfmDefinitionPane::default();
        pane.open_tab(origin.clone()).unwrap();
        let original = pane.active;
        pane.open_tab(nested).unwrap();
        let destination = pane.active;
        pane.comparison = Some(original);
        assert_ne!(original, destination);
        pane.open_tab(origin).unwrap();
        assert_eq!(pane.active, original);
        assert_eq!(pane.tabs.len(), 2);
        pane.close_tab(original);
        assert_eq!(pane.active, destination);
        assert_eq!(pane.comparison, None);
    }

    #[test]
    fn failed_lookup_renders_prominent_error_heading_and_details_in_pane_and_snapshot() {
        use eframe::egui::RawInput;
        use eframe::egui::Shape;

        let mut pane = SfmDefinitionPane {
            open: true,
            ..SfmDefinitionPane::default()
        };
        let origin = query(DiffSide::Head, "helper");
        pane.open_tab(origin).unwrap();
        let active = pane.active;
        let detail = "Missing SFM toolchain lock file (`sfm-toolchain.lock.json`).\nSearched:\n  - C:\\snap\\sfm-toolchain.lock.json";
        pane.get_mut(active).result = Some(Err(detail.into()));

        let snap = pane.snapshot().unwrap();
        assert_eq!(snap.problem.as_deref(), Some(detail));

        let ctx = Context::default();
        theme::configure(&ctx);
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420., 400.))),
                ..RawInput::default()
            },
            |ui| {
                let _ = show_pane_body(&mut pane, ui);
            },
        );
        output.textures_delta.clear();
        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let Shape::Text(text) = &shape.shape {
                    Some(text.galley.text().to_owned())
                } else {
                    None
                }
            })
            .collect();
        assert!(
            texts
                .iter()
                .any(|t| t.contains("SFM definition lookup failed")),
            "{texts:?}"
        );
        assert!(
            texts
                .iter()
                .any(|t| t.contains("Missing SFM toolchain lock file")),
            "{texts:?}"
        );
    }
}
