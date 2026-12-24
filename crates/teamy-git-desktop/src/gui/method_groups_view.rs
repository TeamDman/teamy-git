use super::ComparedMethods;
use super::PickerList;
use super::PickerRow;
use super::ReviewLabel;
use super::theme;
use crate::domain::MethodCoverage;
use crate::domain::SessionId;
use crate::operations::ComparedMethod;
use crate::window_ipc::CompareMethodsAction as Action;
use crate::window_ipc::ReviewIdentity;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use std::collections::BTreeMap;
use std::mem;

impl ComparedMethods {
    pub fn show(
        &mut self,
        ctx: &Context,
        titles: &BTreeMap<SessionId, ReviewLabel>,
        targets: &[ReviewIdentity],
        error: Option<&str>,
    ) -> Option<Action> {
        let palette = theme::palette_from_ctx(ctx);
        let size = ctx.viewport_rect().size();
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(if size.y < 560. { 12. } else { 18. })
            .fill(palette.canvas_color());
        let modal = theme::modal("compare-methods")
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width((size.x - 78.).min(1080.));
                ui.set_height((size.y - 78.).min(705.));
                self.heading(ui);
                self.filter(ui);
                if let Some(message) = error {
                    ui.add(
                        Label::new(theme::secondary(message).color(palette.warning_color()))
                            .truncate(),
                    )
                    .on_hover_text(message);
                }
                ui.separator();
                let height = ui.available_height().max(100.);
                if self.matching.is_empty() {
                    self.empty(ui, height);
                    return None;
                }
                ui.columns(2, |cols| {
                    let open = self.list(&mut cols[0], height);
                    let method = self.selected()?;
                    self.targets(&mut cols[1], height, method, titles, targets, open)
                })
            });
        if modal.should_close() {
            Some(Action::Dismiss)
        } else {
            modal.inner
        }
    }

    fn heading(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button("←  Results   Esc").clicked() {
                ui.close();
            }
            ui.label(theme::title("Changed methods", 20.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(Label::new(theme::secondary(self.report.path.file_name())).truncate())
                    .on_hover_text(self.report.path.as_str());
            });
        });
        if ui.available_height() > 385. {
            ui.label(theme::secondary(format!(
                "Class changed in {} of {} reviews. Methods are grouped by name and descriptor. Their edits can differ.",
                self.report.changed_classes, self.report.targets.len()
            )).size(13.));
        }
    }

    fn filter(&mut self, ui: &mut Ui) {
        let mut changed = false;
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 312.).max(100.);
            let field = ui.add(
                PickerList::query_field(ui, &mut self.query)
                    .desired_width(width)
                    .margin(8)
                    .char_limit(Self::QUERY_LIMIT)
                    .hint_text("Find a method, parameter or change"),
            );
            if mem::take(&mut self.focus) {
                field.request_focus();
            }
            changed = field.changed();
            let n = self.report.every_count;
            for (value, title, count) in [
                (None, "All", self.report.total_methods),
                (Some(MethodCoverage::Every), "Every review", n),
                (
                    Some(MethodCoverage::Subset),
                    "Subset",
                    self.report.total_methods - n,
                ),
            ] {
                changed |= ui
                    .selectable_value(&mut self.coverage, value, format!("{title}  {count}"))
                    .changed();
            }
        });
        if changed {
            self.matching = self.report.matching(&self.query, self.coverage);
            self.list = PickerList::at(0);
        }
    }

    fn empty(&self, ui: &mut Ui, height: f32) {
        if self.report.total_methods > 0 {
            ui.label(theme::secondary(
                "No matching methods. Clear the search or select All.",
            ));
            return;
        }
        ui.label(theme::secondary(
            "No method changes identified. Inspect the individual classes and raw bytes.",
        ));
        ScrollArea::vertical()
            .max_height((height - 48.).max(40.))
            .show(ui, |ui| {
                for target in &self.report.targets {
                    let state = target
                        .jar
                        .as_ref()
                        .map_or("No changed entry", |j| j.kind.label());
                    ui.label(format!(
                        "{}   ·   {state}",
                        target
                            .target
                            .as_deref()
                            .unwrap_or(target.session_id.as_str())
                    ));
                    if let Some(reason) = target.jar.as_ref().and_then(|j| j.reason.as_ref()) {
                        ui.label(theme::secondary(reason));
                    }
                }
            });
    }

    fn list(&mut self, ui: &mut Ui, height: f32) -> bool {
        let report = &self.report;
        let listed = self.matching.len();
        let mut clicked = None;
        // Virtual rows need a stable height, including while the filter changes.
        let wrap = self.longest_signature > if ui.available_width() < 400. { 30 } else { 52 };
        let row_height = if wrap {
            PickerRow::WRAPPED_HEIGHT
        } else {
            PickerRow::HEIGHT
        };
        let open = self.list.show_with_height(
            ui,
            listed,
            (height - 35.).max(row_height),
            row_height,
            true,
            |ui, index, active| {
                let method = &report.methods[self.matching[index]];
                let first = method.changes[0].kind;
                let kind = if method.changes.iter().all(|c| c.kind == first) {
                    first.label()
                } else {
                    "Mixed"
                };
                let count = format!("{}/{}", method.changes.len(), report.targets.len());
                let row = PickerRow {
                    number: index + 1,
                    kind: &count,
                    title: &method.method.name,
                    detail: &method.signature,
                    location: kind,
                    tip: &format!(
                        "{}{}\n{}",
                        method.method.name, method.method.descriptor, method.signature
                    ),
                };
                let hit = if wrap {
                    row.wrapped(ui, active)
                } else {
                    row.show(ui, active)
                };
                if hit {
                    clicked = Some(index);
                }
                false
            },
        );
        if let Some(index) = clicked {
            self.list.selected = index;
        }
        open.is_some()
    }

    fn targets(
        &self,
        ui: &mut Ui,
        height: f32,
        method: &ComparedMethod,
        titles: &BTreeMap<SessionId, ReviewLabel>,
        targets: &[ReviewIdentity],
        enter: bool,
    ) -> Option<Action> {
        let mut action = None;
        ScrollArea::vertical()
            .id_salt(("method-builds", &method.method))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(Label::new(theme::title(&method.method.name, 18.)).truncate())
                    .on_hover_text(&method.method.name);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.label(theme::secondary(&method.signature).size(14.));
                    ui.label(
                        theme::secondary(&method.method.descriptor)
                            .monospace()
                            .size(13.),
                    );
                });
                ui.add_space(4.);
                ui.label(
                    theme::secondary(format!(
                        "Open a change   ·   {} of {} reviews",
                        method.changes.len(),
                        targets.len()
                    ))
                    .color(theme::palette(ui).accent_color()),
                );
                for (index, change) in method.changes.iter().enumerate() {
                    let id = &change.session_id;
                    let title = &titles[id];
                    let detail = change.code_changes.label(change.kind);
                    let button = Button::new(&title.button)
                        .right_text(theme::secondary(detail).size(13.))
                        .truncate();
                    let clicked = ui
                        .add_sized([ui.available_width(), 30.], button)
                        .on_hover_text(format!("{}\n{}\n{id}", title.title, title.detail))
                        .clicked();
                    if (clicked || (enter && index == 0))
                        && let Some(target) = targets.iter().find(|t| t.session_id == *id)
                    {
                        action = Some(Action::Open {
                            session: id.clone(),
                            path: self.report.path.clone(),
                            method: method.method.clone(),
                            expected_view_revision: target.view_revision,
                        });
                    }
                }
            });
        action
    }
}

#[cfg(test)]
mod keyboard {
    use super::super::ComparePicker;
    use super::super::CompareResults;
    use super::Action;
    use super::ComparedMethods;
    use super::SessionId;
    use super::theme;
    use crate::domain::CompareFilter;
    use crate::domain::MethodKey;
    use crate::domain::RepoRelativePath;
    use crate::operations::ReviewJarsOperation;
    use crate::operations::ReviewJarsRequest;
    use crate::operations::SessionMethodsOperation;
    use crate::paths::AppHome;
    use crate::store::SessionStore;
    use crate::window_ipc::CompareAction;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::Key;
    use eframe::egui::Modifiers;
    use eframe::egui::RawInput;
    use std::fs;
    use teamy_git_jar::fixtures::counter;
    use teamy_git_jar::fixtures::jar;
    use teamy_git_jar::fixtures::literal_counter;
    use tempfile::TempDir;

    fn jars(temp: &TempDir) -> (SessionStore, [SessionId; 2], RepoRelativePath) {
        let store = SessionStore::new(AppHome(temp.path().join("app")));
        let sessions = ["one", "two"].map(|id| SessionId::parse(id).unwrap());
        let path = RepoRelativePath::parse("demo/Counter.class").unwrap();
        for (id, a, b) in [
            (&sessions[0], counter(false), counter(true)),
            (
                &sessions[1],
                literal_counter(42, false),
                literal_counter(43, false),
            ),
        ] {
            let file = |name: &str, bytes: &[u8]| {
                let file = temp.path().join(name);
                fs::write(&file, jar(&[(path.as_str(), bytes)]).unwrap()).unwrap();
                file
            };
            ReviewJarsOperation::execute(
                &store,
                ReviewJarsRequest {
                    base: file("base.jar", &a),
                    head: file("head.jar", &b),
                    pair: None,
                    session_id: Some(id.clone()),
                    view_id: None,
                },
            )
            .unwrap();
        }
        (store, sessions, path)
    }

    #[test]
    fn opens_the_right_build_and_overload() {
        let temp = TempDir::new().unwrap();
        let (store, sessions, path) = jars(&temp);
        let ctx = Context::default();
        theme::configure(&ctx);
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: if key == Key::O {
                Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT
            } else {
                Modifiers::NONE
            },
        };
        let frame = |picker: &mut ComparePicker, events: Vec<Event>| {
            let mut action = None;
            ctx.run_ui(
                RawInput {
                    events,
                    ..RawInput::default()
                },
                |_| {
                    if let Some(request) = picker.show(&ctx, None) {
                        action = Some(request);
                    }
                },
            )
            .textures_delta
            .clear();
            action
        };
        let results = CompareResults::load(
            &store,
            &sessions,
            CompareFilter::default(),
            Some(&path),
            None,
            false,
        )
        .unwrap();
        let expected_view_revision = results.targets[0].view_revision;
        let mut picker = ComparePicker::Results(results);
        assert_eq!(frame(&mut picker, vec![]), None);
        assert_eq!(
            frame(&mut picker, vec![key(Key::O)]),
            Some(CompareAction::Methods(Action::show(path.clone())))
        );
        let report = SessionMethodsOperation::load(&store, &sessions, &path).unwrap();
        let ComparePicker::Results(results) = &mut picker else {
            unreachable!()
        };
        results.methods = Some(Box::new(
            ComparedMethods::new(report, String::new(), None, None).unwrap(),
        ));
        assert_eq!(frame(&mut picker, vec![]), None);
        let selected = |picker: &ComparePicker| {
            picker
                .snapshot()
                .methods
                .unwrap()
                .selected
                .unwrap()
                .method
                .descriptor
        };
        assert_eq!(selected(&picker), "()I");
        assert_eq!(frame(&mut picker, vec![key(Key::ArrowDown)]), None);
        assert_eq!(selected(&picker), "(I)I");
        assert_eq!(
            frame(&mut picker, vec![Event::Text("value (int)".into())]),
            None
        );
        assert_eq!(picker.snapshot().methods.unwrap().matching_methods, 1);
        assert_eq!(
            frame(&mut picker, vec![key(Key::Enter)]),
            Some(CompareAction::Methods(Action::Open {
                session: sessions[0].clone(),
                path,
                method: MethodKey {
                    name: "value".into(),
                    descriptor: "(I)I".into()
                },
                expected_view_revision,
            }))
        );
        assert_eq!(
            frame(&mut picker, vec![key(Key::Escape)]),
            Some(CompareAction::Methods(Action::Dismiss))
        );
    }
}
