use super::PickerList;
use super::PickerRow;
use super::theme;
use crate::domain::DiffSide;
use crate::domain::EolMode;
use crate::domain::Revision;
use crate::domain::SearchOptions;
use crate::operations::FilesSearchReport;
use crate::operations::SearchMatch;
use crate::window_ipc::SearchAction as Action;
use crate::window_ipc::SearchPickerSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::FontId;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::TextFormat;
use eframe::egui::Ui;
use eframe::egui::text::CCursorRange;
use eframe::egui::text::LayoutJob;
use eframe::egui::vec2;
use std::mem;

#[derive(Debug, Default)]
pub(super) struct SearchPicker {
    pub options: SearchOptions,
    pub result: Option<FilesSearchReport>,
    pub list: PickerList,
    pub error: Option<String>,
    pub focus: bool,
}

impl SearchPicker {
    pub fn found(options: SearchOptions, report: FilesSearchReport) -> Self {
        Self {
            options,
            result: Some(report),
            list: PickerList::at(0),
            ..Self::default()
        }
    }

    pub fn snapshot(&self) -> SearchPickerSnapshot {
        let result = self.result.as_ref();
        let selected = result.and_then(|r| r.matches.get(self.list.selected));
        SearchPickerSnapshot {
            case_sensitive: self.options.find.case_sensitive,
            whole_word: self.options.find.whole_word,
            changes_only: self.options.changes_only,
            side: self.options.side,
            match_count: result.map(|r| r.match_count),
            matching_files: result.map_or(0, |r| r.matching_files),
            files_searched: result.map_or(0, |r| r.files_searched),
            files_with_matches: result.map_or(0, |r| r.files_with_matches),
            offset: result.map_or(0, |r| r.offset),
            listing: selected.and_then(|h| h.listing),
            truncated_listings: result.map_or(0, |r| r.truncated_listings),
            visible_count: result.map_or(0, |r| r.matches.len()),
            selected_number: selected.map(|h| h.number),
            selected_path: selected.map(|h| h.path.clone()),
            base_line: selected.and_then(|h| h.base_line),
            head_line: selected.and_then(|h| h.head_line),
            column: selected.map(|h| h.column),
        }
    }

    pub fn page(report: &FilesSearchReport, forward: bool) -> Option<usize> {
        PickerList::page(report.offset, report.limit, report.match_count, forward)
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        revision: Revision,
        matching_files: usize,
        eol: EolMode,
        jars: bool,
    ) -> Option<Action> {
        let palette = theme::palette_from_ctx(ctx);
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(20.)
            .fill(palette.canvas_color());
        let modal = theme::modal("search-files").frame(frame).show(ctx, |ui| {
            ui.set_width((ctx.viewport_rect().width() - 108.).min(738.));
            ui.horizontal(|ui| {
                ui.label(theme::title("Search changes", 21.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = Button::new("Close   Esc").frame_when_inactive(false);
                    if ui.add(close).clicked() {
                        ui.close();
                    }
                    if !eol.is_exact() {
                        ui.label(theme::secondary("CRLF aligned"));
                        ui.separator();
                    }
                    let files = if matching_files == 1 { "file" } else { "files" };
                    ui.label(theme::secondary(format!(
                        "{matching_files} filtered {files}"
                    )));
                });
            });
            ui.add_space(6.);
            let action = self.controls(ui);
            if let Some(error) = &self.error {
                ui.colored_label(palette.warning_color(), error);
            }
            self.results(ui, revision, action, jars)
        });
        if modal.should_close() {
            Some(Action::Dismiss)
        } else {
            modal.inner
        }
    }

    fn results(
        &mut self,
        ui: &mut Ui,
        revision: Revision,
        action: Option<Action>,
        jars: bool,
    ) -> Option<Action> {
        let Some(result) = &self.result else {
            let help = if jars {
                "Search resources, ZIP details and bytecode listings. Use Ctrl+F in the reader for generated Java."
            } else {
                "Search literal text in pinned source, including Markdown and removed lines."
            };
            ui.label(theme::secondary(help));
            return action;
        };
        let limited = result.truncated_listings;
        if limited > 0 {
            ui.colored_label(
                theme::palette(ui).warning_color(),
                format!("Some bytecode was omitted. Limited listings: {limited}"),
            );
        }
        let action = action.or_else(|| Self::summary(ui, result));
        if result.matches.is_empty() {
            ui.label(if result.match_count > 0 {
                "No matches on this page. Return to an earlier page."
            } else {
                "No matches. Check the file filters or try a shorter phrase."
            });
            return action;
        }
        let height = ui.ctx().viewport_rect().height() - if limited == 0 { 260. } else { 290. };
        let pick = self.list.show(
            ui,
            result.matches.len(),
            height,
            action.is_none(),
            |ui, i, selected| Self::row(ui, &result.matches[i], selected, self.options.side),
        );
        action.or_else(|| {
            pick.map(|i| Action::Pick {
                number: result.matches[i].number,
                expected_view_revision: revision,
            })
        })
    }

    fn controls(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut submit = false;
        let mut changed = false;
        let find = &mut self.options.find;
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        ui.horizontal(|ui| {
            let field = PickerList::query_field(ui, &mut find.text)
                .margin(8)
                .hint_text("Text to find")
                .desired_width((ui.available_width() - 132.).max(150.))
                .char_limit(1024)
                .show(ui);
            let response = field.response;
            if mem::take(&mut self.focus) {
                response.request_focus();
                let mut state = field.state;
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::select_all(&field.galley)));
                state.store(ui.ctx(), response.id);
            }
            changed = response.changed();
            submit = ui
                .add_enabled(
                    !find.text.is_empty(),
                    Button::new("Search").min_size(vec2(104., 34.)),
                )
                .clicked()
                || (enter
                    && response.lost_focus()
                    && !find.text.is_empty()
                    && (changed || self.result.is_none()));
        });
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .toggle_value(&mut find.case_sensitive, "Aa")
                .on_hover_text("Match case")
                .changed();
            changed |= ui
                .toggle_value(&mut find.whole_word, "Word")
                .on_hover_text("Match a whole identifier")
                .changed();
            ui.separator();
            for (side, label) in [
                (None, "Both"),
                (Some(DiffSide::Base), "Base"),
                (Some(DiffSide::Head), "Head"),
            ] {
                changed |= ui
                    .selectable_value(&mut self.options.side, side, label)
                    .changed();
            }
            ui.separator();
            changed |= ui
                .checkbox(&mut self.options.changes_only, "Changed lines only")
                .changed();
        });
        if changed {
            self.result = None;
            self.error = None;
        }
        if submit {
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            return Some(Action::Run {
                options: self.options.clone(),
                offset: 0,
            });
        }
        None
    }

    fn summary(ui: &mut Ui, result: &FilesSearchReport) -> Option<Action> {
        let mut page = None;
        ui.horizontal(|ui| {
            let first = result.matches.first().map_or(0, |h| h.number);
            let last = result.matches.last().map_or(0, |h| h.number);
            let count = result.match_count;
            let files = result.files_with_matches;
            let hits = if result.offset == 0 && count == last {
                if count == 1 {
                    "1 match".to_owned()
                } else {
                    format!("{count} matches")
                }
            } else {
                format!("{first}–{last} of {count}")
            };
            let noun = if files == 1 { "file" } else { "files" };
            ui.label(theme::secondary(format!("{hits}   ·   {files} {noun}")));
            if result.offset > 0 || count > result.limit {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (forward, label) in [(true, "Next  →"), (false, "←  Previous")] {
                        if ui
                            .add_enabled(Self::page(result, forward).is_some(), Button::new(label))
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

    fn row(ui: &mut Ui, hit: &SearchMatch, selected: bool, side: Option<DiffSide>) -> bool {
        let location = match hit.location(side) {
            Some((DiffSide::Base, n)) => format!("Base {n}"),
            Some((DiffSide::Head, n)) => format!("Head {n}"),
            None => return false,
        };
        let location = match hit.listing {
            Some(kind) if kind.is_class() => format!("Listing   ·   {location}"),
            Some(_) => format!("ZIP report   ·   {location}"),
            None => location,
        };
        let palette = theme::palette(ui);
        let (kind, tint) = match (hit.base_line, hit.head_line) {
            (Some(_), None) => ("Removed", palette.error_color()),
            (None, Some(_)) => ("Added", palette.added_color()),
            _ => ("Context", palette.muted_color()),
        };
        let mut caption = LayoutJob::default();
        let font = FontId::monospace(13.);
        let normal = TextFormat::simple(font.clone(), palette.muted_color());
        let mut highlight = TextFormat::simple(font, palette.accent_ink_color());
        highlight.background = palette.warning_color();
        let range = hit.preview_bytes;
        let before = hit.preview[..range.start].trim_start();
        let prefix = before
            .strip_prefix('…')
            .filter(|p| p.starts_with(char::is_whitespace))
            .map_or(before, str::trim_start);
        caption.append(prefix, 0., normal.clone());
        caption.append(&hit.preview[range.start..range.end], 0., highlight);
        caption.append(&hit.preview[range.end..], 0., normal);
        PickerRow {
            number: hit.number,
            kind,
            title: hit.path.file_name(),
            detail: hit.preview.trim_start(),
            location: &format!("{location}:{}", hit.column),
            tip: &format!("{}\n{}:{}\n{}", hit.path, location, hit.column, hit.preview),
        }
        .styled(ui, selected, tint, caption.into())
    }
}
