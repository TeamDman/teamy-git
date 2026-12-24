use super::CompareResults;
use super::ReviewChoices;
use super::theme;
use crate::domain::CompareFilter;
use crate::window_ipc::CompareAction;
use crate::window_ipc::ComparePickerSnapshot;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Modifiers;

#[derive(Debug)]
pub(super) enum ComparePicker {
    Choose(ReviewChoices),
    Results(CompareResults),
}

impl ComparePicker {
    pub fn resume(&self) -> CompareAction {
        match self {
            Self::Choose(form) => CompareAction::Choose {
                sessions: form.sessions.clone(),
                query: form.query.clone(),
            },
            Self::Results(results) => CompareAction::Run {
                sessions: results.ids(),
                filter: results.report.filter.clone(),
                path: results.selected().map(|p| p.path.clone()),
            },
        }
    }

    pub fn snapshot(&self) -> ComparePickerSnapshot {
        match self {
            Self::Choose(form) => ComparePickerSnapshot {
                sessions: form.sessions.clone(),
                matching_sessions: Some(form.matching.len()),
                filter: CompareFilter {
                    query: form.query.clone(),
                    ..CompareFilter::default()
                },
                ..ComparePickerSnapshot::default()
            },
            Self::Results(results) => {
                let report = &results.report;
                ComparePickerSnapshot {
                    sessions: results.ids(),
                    variant_diff: results.viewer.as_ref().map(|v| Box::new(v.snapshot())),
                    methods: results.methods.as_ref().map(|m| Box::new(m.snapshot())),
                    filter: report.filter.clone(),
                    total_paths: Some(report.total_paths),
                    differences: report.differences,
                    distinct_changes: report.distinct_changes,
                    reviewed_changes: report.reviewed_changes,
                    matching_paths: results.matching.len(),
                    selected: results.selected().cloned(),
                    next_unseen: results.next_unseen().cloned(),
                    targets: results.targets.clone(),
                    ..ComparePickerSnapshot::default()
                }
            }
        }
    }

    pub fn show(&mut self, ctx: &Context, error: Option<&str>) -> Option<CompareAction> {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::R)) {
            return Some(CompareAction::Resume);
        }
        if let Self::Results(results) = self
            && let Some(methods) = results.methods.as_deref_mut()
        {
            return methods
                .show(ctx, &results.titles, &results.targets, error)
                .map(CompareAction::Methods);
        }
        if let Self::Results(results) = self
            && let Some(viewer) = results.viewer.as_deref_mut()
            && let Some(&index) = results.matching.get(results.position)
        {
            return viewer.show(ctx, &results.report.paths[index], &results.titles, error);
        }
        let palette = theme::palette_from_ctx(ctx);
        let frame = Frame::window(&ctx.global_style())
            .inner_margin(if ctx.viewport_rect().height() < 560. {
                14.
            } else {
                22.
            })
            .fill(palette.canvas_color());
        let modal = theme::modal("compare-reviews")
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 90.).min(988.));
                let mut height = (ctx.viewport_rect().height() - 100.).min(618.);
                if let Some(message) = error {
                    height -= ui
                        .colored_label(palette.warning_color(), message)
                        .rect
                        .height()
                        + 10.;
                }
                match self {
                    Self::Choose(form) => form.show(ui, height),
                    Self::Results(results) => results.show(ui, height),
                }
            });
        if modal.should_close() {
            Some(CompareAction::Dismiss)
        } else {
            modal.inner
        }
    }
}

#[test]
fn comparison_keys_reach_the_dialog_over_a_disabled_launcher() {
    use super::LauncherScreen;
    use crate::domain::SessionId;
    use crate::operations::ReviewFoldersOperation;
    use crate::operations::ReviewFoldersRequest;
    use crate::paths::AppHome;
    use crate::store::SessionStore;
    use crate::window_ipc::VariantAction;
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    use std::fs;
    use tempfile::TempDir;

    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let store = SessionStore::new(AppHome(root.join("app")));
    let sessions = ["one", "two"].map(|name| SessionId::parse(name).unwrap());
    fs::create_dir(root.join("base")).unwrap();
    for id in &sessions {
        let head = root.join(id.as_str());
        fs::create_dir(&head).unwrap();
        fs::write(head.join("a.txt"), "shared").unwrap();
        fs::write(head.join("b.txt"), id.as_str()).unwrap();
        ReviewFoldersOperation::execute(
            &store,
            ReviewFoldersRequest {
                base: root.join("base"),
                head,
                session_id: Some(id.clone()),
                view_id: None,
            },
        )
        .unwrap();
    }
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut launcher = LauncherScreen::default();
    let mut frame = |picker: &mut ComparePicker, key: Option<Key>| {
        let modifiers = if key == Some(Key::ArrowDown) {
            Modifiers::NONE
        } else {
            Modifiers::CTRL | Modifiers::COMMAND
        };
        let mut action = None;
        let events = key
            .into_iter()
            .flat_map(|key| {
                [true, false].map(move |pressed| Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                })
            })
            .collect();
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |ui| {
                ui.disable();
                assert!(launcher.show(ui, &mut None, false).is_none());
                if let Some(request) = picker.show(&ctx, None) {
                    action = Some(request);
                }
            },
        )
        .textures_delta
        .clear();
        action
    };
    let mut picker = ComparePicker::Choose(
        ReviewChoices::load(&store, sessions.to_vec(), String::new()).unwrap(),
    );
    assert_eq!(frame(&mut picker, None), None);
    assert_eq!(
        frame(&mut picker, Some(Key::R)),
        Some(CompareAction::Resume)
    );
    assert!(matches!(
        frame(&mut picker, Some(Key::Enter)),
        Some(CompareAction::Run { .. })
    ));
    let filter = CompareFilter::default();
    let results = CompareResults::load(&store, &sessions, filter, None, None, false).unwrap();
    let mut picker = ComparePicker::Results(results);
    assert_eq!(frame(&mut picker, None), None);
    assert_eq!(frame(&mut picker, Some(Key::ArrowDown)), None);
    assert_eq!(
        frame(&mut picker, Some(Key::D)),
        Some(CompareAction::Variants(VariantAction::default()))
    );
    assert!(
        matches!(frame(&mut picker,Some(Key::Enter)),Some(CompareAction::Open {session,path,..}) if session==sessions[0] && path.as_str()=="b.txt")
    );
}
