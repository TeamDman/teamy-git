use super::ChangedFiles;
use super::CompareResults;
use super::PickerRow;
use super::ReviewIcon;
use super::difference_filter;
use super::theme;
use crate::domain::BlobId;
use crate::domain::ChangeOverlap as Overlap;
use crate::domain::CompareFilter;
use crate::domain::SessionId;
use crate::operations::ChangeVariant;
use crate::operations::ComparedPath;
use crate::window_ipc::CompareAction as Action;
use crate::window_ipc::CompareMethodsAction;
use crate::window_ipc::VariantAction;
use eframe::egui::Align;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Id;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use std::mem;

impl CompareResults {
    pub fn show(&mut self, ui: &mut Ui, height: f32) -> Option<Action> {
        if let Some(path) = self.selected()
            && self.can_group(path)
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::O))
        {
            return Some(Action::Methods(CompareMethodsAction::show(
                path.path.clone(),
            )));
        }
        if self.selected().is_some_and(|p| p.variants.len() > 1)
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::D))
        {
            return Some(Action::Variants(VariantAction::default()));
        }
        let mut action = None;
        let start = ui.cursor().top();
        ui.horizontal(|ui| {
            ui.label(theme::title("Compare reviews", 21.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new("Close   Esc").frame_when_inactive(false))
                    .clicked()
                {
                    ui.close();
                }
                if ui
                    .button(format!("Edit reviews ({})", self.targets.len()))
                    .clicked()
                {
                    action = Some(Action::Choose {
                        sessions: self.ids(),
                        query: String::new(),
                    });
                }
                if ui
                    .add(Button::new("Refresh").frame_when_inactive(false))
                    .on_hover_text("Refresh marks and comparisons   Ctrl+R")
                    .clicked()
                {
                    action = Some(Action::Resume);
                }
            });
        });
        self.filters(ui);
        ui.separator();
        let height = (height - (ui.cursor().top() - start) - 40.).max(80.);
        if self.matching.is_empty() {
            ui.label(theme::secondary(
                "No paths match. Try fewer filters or a different set of reviews.",
            ));
            ui.add_space((height - 26.).max(0.));
        } else {
            ui.columns(2, |cols| {
                self.paths(&mut cols[0], height);
                if let Some(path) = self.selected() {
                    let choice = self.versions(&mut cols[1], path, height);
                    action = action.take().or(choice);
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            let palette = theme::palette(ui);
            ui.label(
                theme::secondary(format!(
                    "{} of {} paths",
                    self.matching.len(),
                    self.report.total_paths
                ))
                .color(palette.accent_color()),
            );
            let progress = format!("{} of {} distinct changes reviewed", self.report.reviewed_changes, self.report.distinct_changes);
            ui.label(theme::secondary(progress)).on_hover_text("Each exact change counts once when reviewed in any of these sessions. Marks stay independent.");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(theme::secondary("↑ ↓   Choose path      F6   Return here").size(13.));
            });
        });
        action
    }

    fn filters(&mut self, ui: &mut Ui) {
        let report = &mut self.report;
        let filter = &mut report.filter;
        let before = filter.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = if ui.available_width() < 780. { 6. } else { 11. };
            for (overlap, label, count, hint) in [
                (None, "All", report.total_paths, "All changed paths"),
                (
                    Some(Overlap::Different),
                    "Different",
                    report.different_paths,
                    "Different content, change kind, original path or file mode",
                ),
                (
                    Some(Overlap::Unique),
                    "Only one",
                    report.unique_paths,
                    "Changed in exactly one review",
                ),
                (
                    Some(Overlap::Subset),
                    "Same in some",
                    report.subset_paths,
                    "One identical change in some reviews",
                ),
                (
                    Some(Overlap::Common),
                    "Same in all",
                    report.common_paths,
                    "One identical change in every review",
                ),
            ] {
                ui.selectable_value(&mut filter.overlap, overlap, format!("{label}  {count}"))
                    .on_hover_text(hint);
            }
        });
        let different = filter.overlap == Some(Overlap::Different);
        if !different {
            filter.difference = None;
        }
        ui.horizontal(|ui| {
            let reserve = if different { 516. } else { 366. };
            let field = ui.add(TextEdit::singleline(&mut filter.query).margin(7)
                .hint_text("Filter paths").desired_width((ui.available_width() - reserve).max(112.)).char_limit(256));
            if mem::take(&mut self.focus) {
                field.request_focus();
            }
            if different {
                difference_filter::show(ui, &mut filter.difference, report.differences);
            }
            ChangedFiles::kind_filter(ui, &mut filter.kind);
            ui.checkbox(&mut filter.unseen,"Unseen only")
                .on_hover_text("Keep paths with at least one matching version still pending in every review that includes it.");
            if ui.add_enabled(*filter != CompareFilter::default(), Button::new("Reset")).clicked() {
                *filter = CompareFilter::default();
            }
        });
        if *filter != before {
            let old = self.matching.get(self.position);
            let matching = report.matching(&report.filter);
            self.position = old
                .and_then(|old| matching.iter().position(|i| i == old))
                .unwrap_or_default();
            self.matching = matching;
            self.reveal = true;
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Scroll distances are measured in points"
    )]
    fn paths(&mut self, ui: &mut Ui, height: f32) {
        let len = self.matching.len();
        for (key, delta) in [(Key::ArrowDown, 1), (Key::ArrowUp, len - 1)] {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                self.position = (self.position + delta) % len;
                self.reveal = true;
            }
        }
        ui.spacing_mut().item_spacing.y = 3.;
        let mut scroll = ScrollArea::vertical()
            .id_salt("compared-paths")
            .animated(false)
            .min_scrolled_height(height)
            .max_height(height)
            .auto_shrink([false, false]);
        let stride = PickerRow::HEIGHT + ui.spacing().item_spacing.y;
        if mem::take(&mut self.reveal)
            || self
                .visible_bottom
                .is_some_and(|bottom| bottom > height + 0.5)
        {
            let top = (self.position as f32 + 0.5) * stride - height * 0.5;
            scroll = scroll.vertical_scroll_offset(top.max(0.));
        }
        let output = scroll.show_rows(ui, PickerRow::HEIGHT, len, |ui, visible| {
            for i in visible {
                let path = &self.report.paths[self.matching[i]];
                let reviews = path
                    .variants
                    .iter()
                    .map(|v| v.sessions.len())
                    .sum::<usize>();
                let kind = match path.overlap {
                    Overlap::Different => format!("{} versions", path.variants.len()),
                    Overlap::Unique => "Only one".to_string(),
                    Overlap::Subset => format!("Same in {reviews}"),
                    Overlap::Common => "Same in all".to_string(),
                };
                let location = if path.variants.iter().all(|v| !v.reviewed_in.is_empty()) {
                    "Reviewed"
                } else if self.report.filter.difference.is_none() {
                    path.difference.map_or("", difference_filter::label)
                } else {
                    ""
                };
                let raw = path.path.as_str();
                let tip = path
                    .difference
                    .map(|reason| format!("{raw}\n{}", difference_filter::hint(reason)));
                let detail = raw.rsplit_once('/').map_or("Project root", |(dir, _)| dir);
                if (PickerRow {
                    number: i + 1,
                    kind: &kind,
                    title: path.path.file_name(),
                    detail,
                    location,
                    tip: tip.as_deref().unwrap_or(raw),
                })
                .show(ui, self.position == i)
                {
                    self.position = i;
                }
            }
        });
        let relative = self.position as f32 * stride - output.state.offset.y;
        let bottom = relative + PickerRow::HEIGHT;
        self.visible_bottom =
            (relative >= -0.5 && bottom <= output.inner_rect.height() + 0.5).then_some(bottom);
    }

    fn versions(&self, ui: &mut Ui, path: &ComparedPath, height: f32) -> Option<Action> {
        let top = ui.cursor().top();
        let next = self.next_unseen();
        let clicked = ui
            .horizontal(|ui| {
                let count = path
                    .variants
                    .iter()
                    .map(|v| v.sessions.len())
                    .sum::<usize>();
                let summary = format!("In {count} of {} reviews", self.targets.len());
                ui.label(theme::secondary(summary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled(next.is_some(), Button::new("Open unseen   Ctrl+Enter"))
                        .on_hover_text("Open the first matching version with no review marks")
                        .on_disabled_hover_text("All matching versions have been reviewed")
                        .clicked()
                })
                .inner
            })
            .inner;
        if let Some(target) = next
            && (clicked || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)))
        {
            return Some(Action::Open {
                session: target.session_id.clone(),
                path: path.path.clone(),
                expected_view_revision: target.view_revision,
            });
        }
        let height = (height - (ui.cursor().top() - top)).max(70.);
        ScrollArea::vertical()
            .id_salt(("versions", &path.path))
            .auto_shrink([false, false])
            .max_height(height)
            .min_scrolled_height(height)
            .show(ui, |ui| {
                let mut action = self.version_heading(ui, path);
                for (i, version) in path.variants.iter().enumerate() {
                    Self::heading(ui, version, i + 1);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().button_padding.x = 9.;
                        for id in &version.sessions {
                            if self.button(ui, id, version.reviewed_in.contains(id))
                                && let Some(target) =
                                    self.targets.iter().find(|t| t.session_id == *id)
                            {
                                action = Some(Action::Open {
                                    session: id.clone(),
                                    path: path.path.clone(),
                                    expected_view_revision: target.view_revision,
                                });
                            }
                        }
                    });
                    ui.add_space(6.);
                }
                action
            })
            .inner
    }

    fn can_group(&self, path: &ComparedPath) -> bool {
        self.jar_reviews && path.path.as_str().strip_suffix(".class").is_some()
    }

    fn version_heading(&self, ui: &mut Ui, path: &ComparedPath) -> Option<Action> {
        let group = self.can_group(path);
        let separate = group && ui.available_width() < 420.;
        let title = |ui: &mut Ui| {
            ui.add(Label::new(theme::title(path.path.file_name(), 17.)).truncate())
                .on_hover_text(path.path.as_str());
        };
        if separate {
            title(ui);
        }
        let mut action = None;
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if path.variants.len() > 1
                    && ui
                        .button("Diff versions")
                        .on_hover_text("Compare this file across two reviews   Ctrl+D")
                        .clicked()
                {
                    action = Some(Action::Variants(VariantAction::default()));
                }
                if group
                    && ui
                        .button("Methods")
                        .on_hover_text("Group changed methods across reviews   Ctrl+Shift+O")
                        .clicked()
                {
                    action = Some(Action::Methods(CompareMethodsAction::show(
                        path.path.clone(),
                    )));
                }
                if !separate {
                    ui.with_layout(Layout::left_to_right(Align::Center), title);
                }
            });
        });
        action
    }

    fn heading(ui: &mut Ui, variant: &ChangeVariant, n: usize) {
        let blob = |id: Option<&BlobId>| {
            id.map_or_else(|| "—".to_owned(), |id| format!("{:.8}", id.as_str()))
        };
        let hashes = format!(
            "{} → {}",
            blob(variant.base_blob_id.as_ref()),
            blob(variant.head_blob_id.as_ref())
        );
        let palette = theme::palette(ui);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(
                theme::title(format!("{n}   {:?}", variant.change_kind), 14.)
                    .color(palette.accent_color()),
            );
            ui.label(theme::secondary(hashes).monospace().size(13.));
            if variant.reviewed_in.is_empty() {
                ui.label(
                    theme::secondary("Unseen")
                        .size(13.)
                        .color(palette.warning_color()),
                );
            } else {
                ui.label(
                    theme::secondary("Reviewed")
                        .size(13.)
                        .color(palette.added_color()),
                );
            }
        });
        if let Some(old) = &variant.old_path {
            ui.add(Label::new(theme::secondary(format!("From {old}"))).truncate())
                .on_hover_text(old.as_str());
        }
        if let (Some(base), Some(head)) = (variant.base_mode, variant.head_mode)
            && base != head
        {
            ui.label(theme::secondary(format!(
                "{} → {}",
                base.description(),
                head.description()
            )));
        }
    }

    fn button(&self, ui: &mut Ui, id: &SessionId, reviewed: bool) -> bool {
        let label = &self.titles[id];
        let icon = Id::new(("review-mark", id));
        let response = if reviewed {
            let button = Button::new((Atom::custom(icon, [16., 16.]), &label.button))
                .truncate()
                .atom_ui(ui);
            if let Some(rect) = button.rect(icon) {
                ReviewIcon::Check.paint(ui.painter(), rect, theme::palette(ui).added_color());
            }
            button.response
        } else {
            ui.add(Button::new(format!("{}  →", label.button)).truncate())
        };
        response
            .on_hover_text(format!("Open {}\n{}\n{id}", label.title, label.detail))
            .clicked()
    }
}
