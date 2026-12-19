use super::PickerList;
use super::PickerRow;
use super::ReviewWindowState;
use super::theme;
use crate::document::DocumentLink;
use crate::document::DocumentNavigation;
use crate::document::LinkTarget;
use crate::domain::Revision;
use crate::window_ipc::LinkAction as Action;
use crate::window_ipc::LinkPickerSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use std::mem;

/// Keep only indices into the pinned document. No URL or document text
/// needs to travel in a live status response.
#[derive(Debug)]
pub(super) struct LinkPicker {
    headings: bool,
    query: String,
    matching: Vec<usize>,
    list: PickerList,
    focus: bool,
    inspecting: bool,
    pub error: Option<String>,
}

impl LinkPicker {
    pub fn new(nav: &DocumentNavigation, headings: bool, query: String) -> Self {
        let mut picker = Self {
            headings,
            query,
            matching: Vec::new(),
            list: PickerList::default(),
            focus: true,
            inspecting: false,
            error: None,
        };
        picker.filter(nav);
        picker
    }

    pub fn address(nav: &DocumentNavigation, number: usize) -> Self {
        let mut picker = Self::new(nav, false, String::new());
        picker.list = PickerList::at(number - 1);
        picker.inspecting = true;
        picker
    }

    pub fn snapshot(&self) -> LinkPickerSnapshot {
        LinkPickerSnapshot {
            headings: self.headings,
            selected_number: self.matching.get(self.list.selected).map(|i| i + 1),
            match_count: self.matching.len(),
            inspecting_address: self.inspecting,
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
                    .filter(|(_, l)| matches(&l.label, &l.destination))
                    .map(|(i, _)| i),
            );
        }
    }

    pub fn show(&mut self, ctx: &Context, state: &ReviewWindowState) -> Option<Action> {
        let Some(nav) = state.markdown() else {
            return Some(Action::Dismiss);
        };
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(20.)
            .fill(theme::CANVAS);
        let modal = theme::modal("document-links").frame(frame).show(ctx, |ui| {
            ui.set_width((ctx.viewport_rect().width() - 108.).min(750.));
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
                });
            });
            ui.add_space(6.);
            if self.inspecting {
                let link = self
                    .matching
                    .get(self.list.selected)
                    .and_then(|i| nav.links.get(*i));
                if let Some(link) = link {
                    if Self::inspect(ui, link) {
                        self.inspecting = false;
                        self.focus = true;
                        self.list = PickerList::at(self.list.selected);
                    }
                    return None;
                }
                return Some(Action::Dismiss);
            }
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
            });
            let hint = if self.headings {
                "Find a heading"
            } else {
                "Find a link by label, file or address"
            };
            let input = ui.add(
                TextEdit::singleline(&mut self.query)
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
                    theme::WARNING,
                    "This document exceeded the link limit. Only the first links are shown.",
                );
            }
            if let Some(error) = &self.error {
                ui.colored_label(theme::WARNING, error);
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
            } else {
                "No matching links."
            }));
            return None;
        }
        let height =
            ui.ctx().viewport_rect().height() - if self.error.is_some() { 300. } else { 229. };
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
                    nav.links
                        .get(index)
                        .is_some_and(|link| Self::row(ui, link, selected))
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
                repo: None,
            }
        })
    }

    fn row(ui: &mut Ui, link: &DocumentLink, selected: bool) -> bool {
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
        PickerRow {
            number: link.number,
            kind,
            title: &link.label,
            detail: &detail,
            location: &format!("Line {}", link.line),
            tip: &link.destination,
        }
        .show(ui, selected)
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
