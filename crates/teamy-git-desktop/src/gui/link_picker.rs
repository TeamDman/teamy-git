use super::PickerList;
use super::PickerRow;
use super::ReviewWindowState;
use super::theme;
use crate::document::DocumentLink;
use crate::document::DocumentNavigation;
use crate::document::LinkTarget;
use crate::domain::Revision;
use crate::operations::FilesLinksReport;
use crate::operations::LinkCheck;
use crate::operations::LinkFilter;
use crate::operations::LinkStatus;
use crate::operations::LinkValidation;
use crate::window_ipc::LinkAction as Action;
use crate::window_ipc::LinkPickerSnapshot;
use crate::window_ipc::LinkValidationSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use std::mem;

/// Keep only indices into the pinned document. No URL or document text
/// needs to travel in a live status response.
#[derive(Debug)]
pub(super) struct LinkPicker {
    headings: bool,
    query: String,
    matching: Vec<usize>,
    validation: Option<LinkValidation>,
    status: LinkFilter,
    repo: Option<String>,
    list: PickerList,
    focus: bool,
    inspecting: bool,
    pub error: Option<String>,
}

impl LinkPicker {
    pub fn new(nav: &DocumentNavigation, headings: bool, query: String) -> Self {
        let mut picker = Self::empty(headings, query);
        picker.filter(nav);
        picker
    }

    fn empty(headings: bool, query: String) -> Self {
        Self {
            headings,
            query,
            matching: Vec::new(),
            validation: None,
            status: LinkFilter::All,
            repo: None,
            list: PickerList::default(),
            focus: true,
            inspecting: false,
            error: None,
        }
    }

    pub fn checked(
        report: FilesLinksReport,
        query: String,
        filter: LinkFilter,
        repo: Option<String>,
    ) -> Self {
        let nav = DocumentNavigation {
            links: report.links,
            headings: report.headings,
            links_truncated: report.links_truncated,
        };
        let mut picker = Self::empty(false, query);
        picker.validation = report.validation;
        picker.status = filter;
        picker.repo = repo;
        picker.filter(&nav);
        picker
    }

    /// Retain the original query, verification results and selected row.
    pub fn select_number(&mut self, number: usize, inspecting: bool) -> bool {
        if !self.headings
            && let Some(index) = self.matching.iter().position(|n| *n + 1 == number)
        {
            self.list = PickerList::at(index);
            self.inspecting = inspecting;
            self.focus = !inspecting;
            self.error = None;
            return true;
        }
        false
    }

    fn checks(&mut self, ui: &mut Ui, nav: &DocumentNavigation) {
        let Some(summary) = self.validation.as_ref() else {
            return;
        };
        let palette = theme::palette(ui);
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for (status, name, count, color) in [
                (
                    LinkFilter::All,
                    "All",
                    summary.results.len(),
                    palette.text_color(),
                ),
                (
                    LinkFilter::Verified,
                    "Verified",
                    summary.verified,
                    palette.added_color(),
                ),
                (
                    LinkFilter::Problems,
                    "Problems",
                    summary.problems,
                    palette.error_color(),
                ),
                (
                    LinkFilter::Unchecked,
                    "Unchecked",
                    summary.unchecked,
                    palette.warning_color(),
                ),
            ] {
                let text = theme::secondary(format!("{name}   {count}")).color(if count == 0 {
                    palette.muted_color()
                } else {
                    color
                });
                changed |= ui
                    .selectable_value(&mut self.status, status, text)
                    .changed();
            }
        });
        if changed {
            self.filter(nav);
            self.focus = true;
        }
    }

    fn check_snapshot(&self) -> Option<LinkValidationSnapshot> {
        let validation = self.validation.as_ref().filter(|_| !self.headings)?;
        let selected = self
            .matching
            .get(self.list.selected)
            .and_then(|n| validation.results.get(*n));
        Some(LinkValidationSnapshot {
            verified: validation.verified,
            problems: validation.problems,
            unchecked: validation.unchecked,
            filter: self.status,
            selected_status: selected.map(|check| check.status),
        })
    }

    pub fn resume(&mut self) -> bool {
        if !self.inspecting {
            return false;
        }
        self.inspecting = false;
        self.focus = true;
        self.list = PickerList::at(self.list.selected);
        true
    }

    pub fn snapshot(&self) -> LinkPickerSnapshot {
        LinkPickerSnapshot {
            headings: self.headings,
            selected_number: self.matching.get(self.list.selected).map(|i| i + 1),
            match_count: self.matching.len(),
            inspecting_address: self.inspecting,
            validation: self.check_snapshot(),
        }
    }

    fn filter(&mut self, nav: &DocumentNavigation) {
        self.list = PickerList::at(0);
        self.error = None;
        let query = self.query.to_lowercase();
        let words = query.split_whitespace().collect::<Vec<_>>();
        let matches = |label: &str, destination: &str| {
            if words.is_empty() {
                return true;
            }
            let label = label.to_lowercase();
            let destination = destination.to_lowercase();
            words
                .iter()
                .all(|word| label.contains(word) || destination.contains(word))
        };
        self.matching.clear();
        if self.headings {
            self.matching.extend(
                nav.headings
                    .iter()
                    .enumerate()
                    .filter(|(_, h)| matches(&h.text, &h.fragment))
                    .map(|(i, _)| i),
            );
        } else {
            self.matching.extend(
                nav.links
                    .iter()
                    .enumerate()
                    .filter(|(i, l)| {
                        self.validation
                            .as_ref()
                            .is_none_or(|v| self.status.accepts(v.results[*i].status))
                            && matches(&l.label, &l.destination)
                    })
                    .map(|(i, _)| i),
            );
        }
    }

    fn tabs(&mut self, ui: &mut Ui, nav: &DocumentNavigation) -> Option<Action> {
        let mut check = false;
        ui.horizontal(|ui| {
            if ui
                .selectable_value(
                    &mut self.headings,
                    false,
                    format!("Links   {}", nav.links.len()),
                )
                .changed()
                | ui.selectable_value(
                    &mut self.headings,
                    true,
                    format!("Headings   {}", nav.headings.len()),
                )
                .changed()
            {
                self.filter(nav);
                self.focus = true;
            }
            if !self.headings && !nav.links.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if self.validation.is_some() {
                        "Recheck"
                    } else {
                        "Check links"
                    };
                    check = ui
                        .button(label)
                        .on_hover_text("Check files, headings and code citations locally.")
                        .clicked();
                });
            }
        });
        if check {
            return Some(Action::Check {
                query: self.query.clone(),
                filter: self.status,
                repo: self.repo.clone(),
            });
        }
        if !self.headings {
            self.checks(ui, nav);
        }
        None
    }

    pub fn show(&mut self, ctx: &Context, state: &ReviewWindowState) -> Option<Action> {
        let Some(nav) = state.markdown() else {
            return Some(Action::Dismiss);
        };
        let palette = theme::palette_from_ctx(ctx);
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(20.)
            .fill(palette.canvas_color());
        let modal = theme::modal("document-links").frame(frame).show(ctx, |ui| {
            ui.set_width((ctx.viewport_rect().width() - 108.).min(750.));
            let mut source = false;
            ui.horizontal(|ui| {
                ui.label(theme::title(
                    if self.inspecting {
                        "Link address"
                    } else {
                        "In this document"
                    },
                    21.,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(Button::new("Close   Esc").frame_when_inactive(false))
                        .clicked()
                    {
                        ui.close();
                    }
                    if !self.headings && !self.matching.is_empty() {
                        source = ui
                            .button("Show source")
                            .on_hover_text("Jump to this link in Markdown source   Ctrl+Enter")
                            .clicked()
                            || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
                    }
                });
            });
            if source && let Some(&index) = self.matching.get(self.list.selected) {
                return Some(Action::Source {
                    number: index + 1,
                    expected_view_revision: state.view.view_revision,
                });
            }
            ui.add_space(6.);
            if self.inspecting {
                let link = self
                    .matching
                    .get(self.list.selected)
                    .and_then(|i| nav.links.get(*i));
                if let Some(link) = link {
                    if Self::inspect(ui, link) {
                        return Some(Action::Resume);
                    }
                    return None;
                }
                return Some(Action::Dismiss);
            }
            if let Some(action) = self.tabs(ui, nav) {
                return Some(action);
            }
            let hint = if self.headings {
                "Find a heading"
            } else {
                "Find a link by label, file or address"
            };
            let input = ui.add(
                PickerList::query_field(ui, &mut self.query)
                    .desired_width(f32::INFINITY)
                    .hint_text(hint),
            );
            if mem::take(&mut self.focus) {
                input.request_focus();
            }
            if input.changed() {
                self.filter(nav);
            }
            if nav.links_truncated && !self.headings {
                ui.colored_label(
                    palette.warning_color(),
                    "This document exceeded the link limit. Only the first links are shown.",
                );
            }
            if let Some(error) = &self.error {
                ui.colored_label(palette.warning_color(), error);
            }
            self.results(ui, nav, state.view.view_revision)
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
        nav: &DocumentNavigation,
        revision: Revision,
    ) -> Option<Action> {
        if self.matching.is_empty() {
            ui.label(theme::secondary(if self.headings {
                "No matching headings."
            } else if self.query.is_empty() && self.status==LinkFilter::Problems {
                "No missing files, headings or line ranges found. See Unchecked for unresolved targets."
            }else {
                "No matching links."
            }));
            return None;
        }
        let height = ui.ctx().viewport_rect().height()
            - if self.error.is_some() { 300. } else { 229. }
            - if !self.headings && self.validation.is_some() {
                38.
            } else {
                0.
            };
        let pick = self
            .list
            .show(ui, self.matching.len(), height, true, |ui, i, selected| {
                let index = self.matching[i];
                if self.headings {
                    let Some(heading) = nav.headings.get(index) else {
                        return false;
                    };
                    PickerRow {
                        number: heading.number,
                        kind: &format!("H{}", heading.level),
                        title: &heading.text,
                        detail: &format!("#{}", heading.fragment),
                        location: &format!("Line {}", heading.line),
                        tip: "Jump to this heading",
                    }
                    .show(ui, selected)
                } else {
                    nav.links.get(index).is_some_and(|link| {
                        Self::row(
                            ui,
                            link,
                            selected,
                            self.validation.as_ref().and_then(|v| v.results.get(index)),
                        )
                    })
                }
            })?;
        let number = self.matching[pick] + 1;
        Some(if self.headings {
            Action::Heading {
                number,
                expected_view_revision: revision,
            }
        } else {
            Action::Follow {
                number,
                expected_view_revision: revision,
                repo: if matches!(nav.links[number - 1].target, LinkTarget::Github { .. }) {
                    self.repo.clone()
                } else {
                    None
                },
            }
        })
    }

    fn row(ui: &mut Ui, link: &DocumentLink, selected: bool, check: Option<&LinkCheck>) -> bool {
        let (kind, detail) = match &link.target {
            LinkTarget::Github {
                path,
                commit,
                fragment,
                ..
            } => {
                let span = fragment
                    .as_ref()
                    .map_or_else(String::new, |f| format!("  ·  {f}"));
                ("Code", format!("{}   {path}{span}", commit.short()))
            }
            LinkTarget::Local { .. } => ("Local", link.destination.clone()),
            LinkTarget::External => ("Web", link.destination.clone()),
            LinkTarget::Unsupported => ("Address", link.destination.clone()),
        };
        let row = PickerRow {
            number: link.number,
            kind,
            title: &link.label,
            detail: &detail,
            location: &format!("Line {}", link.line),
            tip: &link.destination,
        };
        let Some(check) = check else {
            return row.show(ui, selected);
        };
        let palette = theme::palette(ui);
        let status = check.status;
        let color = if status.is_problem() {
            palette.error_color()
        } else if status == LinkStatus::Verified {
            palette.added_color()
        } else {
            palette.warning_color()
        };
        let (kind, message) = match status {
            LinkStatus::Verified => ("Verified", String::new()),
            LinkStatus::MissingFile => ("Missing", "File not found at the pinned commit".into()),
            LinkStatus::UnresolvedFragment => {
                ("Fragment", "No matching heading or line range".into())
            }
            LinkStatus::OutsideFile => (
                "Range",
                format!("Target has {} lines", check.line_count.unwrap_or(0)),
            ),
            LinkStatus::MissingCommit => (
                "Need repo",
                "Add a workspace root containing the cited commit".into(),
            ),
            LinkStatus::OutsideSnapshot => (
                "Not saved",
                "Only changed files are in this snapshot".into(),
            ),
            LinkStatus::External => ("Web", "External address left unchecked".into()),
            LinkStatus::Unsupported => ("Address", "Unsupported destination".into()),
            LinkStatus::Unavailable => ("Unavailable", "Target cannot be checked locally".into()),
            LinkStatus::LimitReached => ("Skipped", "Local check limit reached".into()),
        };
        let caption = if message.is_empty() || status == LinkStatus::External {
            detail.clone()
        } else {
            format!("{message}   ·   {detail}")
        };
        let tip = if message.is_empty() {
            link.destination.clone()
        } else {
            format!("{message}\n{}", link.destination)
        };
        PickerRow {
            kind,
            tip: &tip,
            ..row
        }
        .styled(
            ui,
            selected,
            color,
            theme::secondary(caption).size(13.).into(),
        )
    }

    fn inspect(ui: &mut Ui, link: &DocumentLink) -> bool {
        ui.add(Label::new(theme::title(&link.label, 17.)).truncate());
        ui.label(theme::secondary(
            "Select the address to copy it. Teamy Git won’t open an external address.",
        ));
        ui.add_space(6.);
        ScrollArea::vertical().max_height(128.).show(ui, |ui| {
            ui.add(Label::new(&link.destination).selectable(true).wrap());
        });
        ui.add_space(10.);
        ui.button("Back to links").clicked()
    }
}
