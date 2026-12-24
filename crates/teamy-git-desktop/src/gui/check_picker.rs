use super::PickerList;
use super::PickerRow;
use super::theme;
use crate::domain::DiffSide;
use crate::domain::Revision;
use crate::operations::FilesChecksReport;
use crate::operations::ReviewCheck;
use crate::window_ipc::CheckAction as Action;
use crate::window_ipc::CheckPickerSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::ComboBox;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::Popup;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::vec2;
use teamy_git_checks::ReviewTopic;

#[derive(Debug)]
pub(super) struct CheckPicker {
    pub report: FilesChecksReport,
    topic: Option<ReviewTopic>,
    focus: String,
    visible: Vec<usize>,
    list: PickerList,
    pub error: Option<String>,
}

impl CheckPicker {
    pub fn new(report: FilesChecksReport, topic: Option<ReviewTopic>, focus: String) -> Self {
        let mut picker = Self {
            report,
            topic,
            focus,
            visible: vec![],
            list: PickerList::default(),
            error: None,
        };
        picker.filter(topic);
        picker
    }

    fn suggestion(&self) -> Option<ReviewTopic> {
        self.report.focus.as_ref()?.suggested_topic
    }

    fn filter(&mut self, topic: Option<ReviewTopic>) {
        self.topic = topic;
        self.visible = self
            .report
            .checks
            .iter()
            .enumerate()
            .filter_map(|(i, hit)| topic.is_none_or(|t| hit.topic == t).then_some(i))
            .collect();
        let suggested = self.suggestion().and_then(|t| {
            self.visible
                .iter()
                .position(|&i| self.report.checks[i].topic == t)
        });
        self.list = PickerList::at(suggested.unwrap_or(0));
    }

    pub fn visible_check(&self, number: usize) -> Option<&ReviewCheck> {
        self.report
            .checks
            .get(number.checked_sub(1)?)
            .filter(|hit| self.topic.is_none_or(|t| hit.topic == t))
    }

    pub fn snapshot(&self) -> CheckPickerSnapshot {
        let selected = self
            .visible
            .get(self.list.selected)
            .map(|&i| self.report.checks[i].clone());
        CheckPickerSnapshot {
            path: self.report.path.clone(),
            matching_files: self.report.matching_files,
            topics: self.report.topics.clone(),
            files_checked: self.report.files_checked,
            total_count: self.report.checks.len(),
            visible_count: self.visible.len(),
            selected_number: selected.as_ref().map(|hit| hit.number),
            selected,
            topic: self.topic,
            include_new_throws: self.report.include_new_throws,
            skipped_throws: self.report.skipped_throws,
            focused: self.report.focus.is_some(),
            suggested_topic: self.suggestion(),
        }
    }

    pub fn show(&mut self, ctx: &Context, revision: Revision) -> Option<Action> {
        let palette = theme::palette_from_ctx(ctx);
        let modal = theme::modal("review-checks")
            .frame(
                Frame::window(&ctx.global_style())
                    .inner_margin(20.)
                    .fill(palette.canvas_color()),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 108.).min(716.));
                ui.horizontal(|ui| {
                    ui.label(theme::title("Review checks", 21.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::new("Close   Esc").frame_when_inactive(false))
                            .clicked()
                        {
                            ui.close();
                        }
                        if !self.report.eol.is_exact() {
                            ui.label(theme::secondary("CRLF aligned"));
                            ui.separator();
                        }
                        let stats = format!(
                            "{} checks   ·   {} of {} files read",
                            self.report.checks.len(),
                            self.report.files_checked,
                            self.report.matching_files
                        );
                        ui.label(theme::secondary(stats)).on_hover_text(
                            "Checks run on readable text changes. Binary files are skipped.",
                        );
                    });
                });
                ui.add_space(5.);
                let mut action = self.options(ui);
                let (request, editing) = self.focus_input(ui);
                action = action.or(request);
                if let Some(error) = &self.error {
                    ui.add(
                        Label::new(theme::secondary(error).color(palette.warning_color()))
                            .truncate(),
                    )
                    .on_hover_text(error);
                }
                if self.visible.is_empty() {
                    ui.add_space(12.);
                    ui.label(if self.report.matching_files == 0 {
                        "No files match the current filters."
                    } else if self.topic.is_some() {
                        "No checks for this topic. Choose All topics to see the other checks."
                    } else {
                        "No matching checks in these changes. Review other risks manually."
                    });
                } else {
                    ui.add_space(4.);
                    if let Some(number) = self.results(ui, !editing && !Popup::is_any_open(ctx)) {
                        action = Some(Action::Pick {
                            number,
                            expected_view_revision: revision,
                        });
                    }
                }
                action
            });
        if modal.should_close() {
            Some(Action::Dismiss)
        } else {
            modal.inner
        }
    }

    fn options(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut topic = self.topic;
        let mut current = self.report.path.is_some();
        let mut exceptions = self.report.include_new_throws;
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("check-topic")
                .width(195.)
                .selected_text(topic.map_or_else(
                    || "All topics".to_owned(),
                    |t| format!("{}  ({})", t.label(), self.visible.len()),
                ))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut topic, None, "All topics");
                    for summary in &self.report.topics {
                        ui.selectable_value(
                            &mut topic,
                            Some(summary.topic),
                            format!("{}  ({})", summary.topic.label(), summary.count),
                        )
                        .on_hover_text(&summary.question);
                    }
                });
            ui.checkbox(&mut current, "Current file only")
                .on_hover_text("Leave unchecked to scan the filtered file list.");
            let hint = if self.report.skipped_throws > 0 {
                format!(
                    "Include {} throw statements skipped in entirely new files.",
                    self.report.skipped_throws
                )
            } else {
                "Also check throw statements in entirely new files.".to_owned()
            };
            ui.checkbox(&mut exceptions, "Throws in new files")
                .on_hover_text(hint);
        });
        if topic != self.topic {
            self.filter(topic);
        }
        (current != self.report.path.is_some() || exceptions != self.report.include_new_throws)
            .then_some(Action::Open {
                current_file: current,
                include_new_throws: exceptions,
                topic,
                focus: None,
            })
    }

    fn focus_input(&mut self, ui: &mut Ui) -> (Option<Action>, bool) {
        let mut action = None;
        let mut editing = false;
        ui.horizontal(|ui|{
            let response=ui.add(TextEdit::singleline(&mut self.focus)
                .margin(8).desired_width((ui.available_width()-168.).max(120.))
                .hint_text("Optional focus, e.g. performance of loops"));
            if response.changed() {
                self.error=None;
                self.report.focus=None;
            }
            editing=response.has_focus() || response.lost_focus();
            let submit=ui.add_enabled(!self.focus.trim().is_empty(), Button::new("Suggest locally").min_size(vec2(136.,34.)))
                .on_hover_text("Send only the focus and topic labels to local Julia on the CPU. Source files stay out of the prompt.")
                .clicked();
            if !self.focus.trim().is_empty() && (submit || (editing && ui.input_mut(|i|i.consume_key(Modifiers::NONE,Key::Enter)))) {
                action=Some(Action::Open{current_file:self.report.path.is_some(), include_new_throws:self.report.include_new_throws,topic:None,focus:Some(self.focus.trim().into())});
            }
        });
        if self.report.focus.is_some() {
            if let Some(topic) = self.suggestion() {
                let matches = self
                    .report
                    .topics
                    .iter()
                    .find(|s| s.topic == topic)
                    .map_or(0, |s| s.count);
                ui.horizontal(|ui| {
                    ui.label(theme::secondary("Julia suggests"));
                    if ui
                        .selectable_label(
                            self.topic == Some(topic),
                            format!("{}   ·   {matches} checks", topic.label()),
                        )
                        .on_hover_text("Toggle this topic filter")
                        .clicked()
                    {
                        self.filter((self.topic != Some(topic)).then_some(topic));
                    }
                });
            } else {
                ui.label(theme::secondary(
                    "No agreement between topic orders. Choose a topic above.",
                ));
            }
        }
        (action, editing)
    }

    fn results(&mut self, ui: &mut Ui, keyboard: bool) -> Option<usize> {
        let height = ui.ctx().viewport_rect().height()
            - 252.
            - if self.report.focus.is_some() { 38. } else { 0. }
            - if self.error.is_some() { 34. } else { 0. };
        let i = self.list.show(
            ui,
            self.visible.len(),
            height,
            keyboard,
            |ui, i, selected| {
                let hit = &self.report.checks[self.visible[i]];
                let side = match hit.side {
                    DiffSide::Base => "Base",
                    DiffSide::Head => "Head",
                };
                PickerRow {
                    number: hit.number,
                    kind: hit.topic.label(),
                    title: hit.path.file_name(),
                    detail: hit.topic.question(),
                    location: &format!("{side} {}", hit.line),
                    tip: &format!(
                        "{}\n{}  ·  {side} {}  ·  Change {}",
                        hit.topic.question(),
                        hit.path,
                        hit.line,
                        hit.change
                    ),
                }
                .show(ui, selected)
            },
        )?;
        Some(self.report.checks[self.visible[i]].number)
    }
}
