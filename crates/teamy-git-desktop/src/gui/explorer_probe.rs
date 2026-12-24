use super::AttachedReviewSession;
use super::ReviewWindowState;
use crate::domain::FileFilter;
#[cfg(test)]
use crate::domain::RepoRelativePath;
use crate::domain::WindowId;
#[cfg(test)]
use crate::operations::ExplorerBounds;
use crate::operations::ExplorerItems;
use crate::operations::ExplorerMeasurement;
use crate::operations::ExplorerPage;
use crate::operations::ExplorerRowsOperation;
#[cfg(test)]
use crate::operations::ExplorerViewport;
#[cfg(test)]
use crate::operations::RowPaint;
use crate::window_ipc::ReviewIdentity;
use crate::window_ipc::WindowRpcErrorKind as Kind;
use crate::window_ipc::WindowRpcResponse as Response;
#[cfg(test)]
use eframe::egui::Rect;
#[cfg(test)]
use eframe::egui::Ui;
use std::process;
use tokio::sync::oneshot;

#[derive(Debug)]
pub(super) struct PendingExplorerPage {
    pub page: ExplorerPage,
    pub reply: oneshot::Sender<Response>,
}

impl PendingExplorerPage {
    pub(super) fn finish(self, active: Option<&mut AttachedReviewSession>, id: &WindowId) {
        let response = if let Some(active) = active {
            match active.explorer.probe.take() {
                Some(probe) if probe.matches(&active.state) => {
                    probe.response(&active.state, self.page, id)
                }
                _ => Response::error(
                    Kind::InvalidInput,
                    "The Explorer changed during inspection. Read the rows again.",
                ),
            }
        } else {
            Response::error(Kind::NoReviewAttached, "no review attached")
        };
        let _ = self.reply.send(response);
    }
}

/// Collect only for a requested frame. Each additional layout pass starts
/// from an empty probe so discarded passes cannot leave stale rectangles.
#[derive(Debug)]
pub(super) struct ExplorerProbe {
    identity: ReviewIdentity,
    filter: FileFilter,
    measurement: ExplorerMeasurement,
}

#[cfg(test)]
pub(super) struct PaintedRow<'a> {
    pub path: &'a RepoRelativePath,
    pub folder: bool,
    pub rect: Rect,
    pub label: String,
    pub parent: Option<String>,
    pub badge: Option<String>,
}

impl ExplorerProbe {
    pub(super) fn new(state: &ReviewWindowState) -> Self {
        Self {
            identity: state.identity(),
            filter: state.file_filter.clone(),
            measurement: ExplorerMeasurement::default(),
        }
    }

    fn matches(&self, state: &ReviewWindowState) -> bool {
        self.identity == state.identity() && self.filter == state.file_filter
    }

    fn response(&self, state: &ReviewWindowState, page: ExplorerPage, id: &WindowId) -> Response {
        let items = if state.show_tree() {
            ExplorerItems::Tree(&state.tree_rows)
        } else {
            ExplorerItems::Matches(&state.files, &state.matching_files)
        };
        match ExplorerRowsOperation::live(
            &state.view,
            &items,
            page,
            &self.filter,
            id,
            &self.measurement,
        ) {
            Ok(report) => Response::ExplorerRows {
                window_id: id.clone(),
                pid: process::id(),
                report: Box::new(report),
            },
            Err(error) => ReviewWindowState::rpc_error(&error),
        }
    }

    // A scroll can leave focus on an offscreen row. Expanded reports must
    // still identify it even though no rectangle was painted for that row.
    #[cfg(test)]
    pub(super) fn focus(&mut self, focused: Option<usize>) {
        self.measurement.focused = focused;
    }

    #[cfg(test)]
    pub(super) fn visible_bounds(ui: &Ui, rect: Rect) -> Option<ExplorerBounds> {
        let intersection = rect
            .intersect(ui.clip_rect())
            .intersect(ui.ctx().viewport_rect());
        let pixels = bounds(intersection, ui.ctx().pixels_per_point());
        (pixels.left < pixels.right && pixels.top < pixels.bottom).then_some(pixels)
    }

    #[cfg(test)]
    pub(super) fn record(&mut self, ui: &Ui, index: usize, row: PaintedRow<'_>) {
        let Some(visible_bounds) = Self::visible_bounds(ui, row.rect) else {
            return;
        };
        let scale = ui.ctx().pixels_per_point();
        let clip = ui.clip_rect().intersect(ui.ctx().viewport_rect());
        let number = index + 1;
        let viewport = self
            .measurement
            .viewport
            .get_or_insert_with(|| ExplorerViewport {
                frame: ui.ctx().cumulative_frame_nr(),
                pixels_per_point: scale,
                clip: bounds(clip, scale),
                first_path: row.path.clone(),
                first_is_folder: row.folder,
                first_number: number,
                last_number: number,
            });
        viewport.last_number = number;
        self.measurement.rows.insert(
            index,
            RowPaint {
                bounds: bounds(row.rect, scale),
                visible_bounds,
                display_label: row.label,
                parent_label: row.parent,
                badge: row.badge,
            },
        );
    }
}

#[cfg(test)]
#[expect(
    clippy::cast_possible_truncation,
    reason = "Round to the same pixel edges used by the renderer"
)]
fn bounds(rect: Rect, scale: f32) -> ExplorerBounds {
    let pixel = |point: f32| (point * scale).round() as i32;
    ExplorerBounds {
        left: pixel(rect.left()),
        top: pixel(rect.top()),
        right: pixel(rect.right()),
        bottom: pixel(rect.bottom()),
    }
}

#[test]
fn moving_focus_at_fractional_scales_keeps_the_whole_row_inside_the_clip() {
    use super::ChangedFiles;
    use super::test_review::markdown_fixture;
    use super::theme;
    use crate::domain::ExplorerFocus;
    use crate::operations::ChangedFileReport;
    use eframe::egui::Context;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::ViewportId;
    use eframe::egui::vec2;
    let (_dir, mut state) = markdown_fixture("Sample");
    state.files = (0..1955)
        .map(|i| ChangedFileReport {
            path: RepoRelativePath::parse(format!("files/{i:04}.md")).unwrap(),
            ..state.files[0].clone()
        })
        .collect();
    state
        .session
        .reviewed_files
        .push(state.files[1].path.clone());
    state.rebuild_matches();
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
        let ctx = Context::default();
        theme::configure(&ctx);
        let mut explorer = ChangedFiles::default();
        for i in [1452, 1453, 1447, 1301, 47, 48, 1740, 88, 500] {
            let row = state.explorer_row(i).unwrap();
            state
                .focus_explorer(ExplorerFocus::Row(row), state.view.view_revision)
                .unwrap();
            let size = Rect::from_min_size(Pos2::ZERO, vec2(196., 510.));
            let mut input = RawInput {
                screen_rect: Some(size),
                ..RawInput::default()
            };
            input
                .viewports
                .entry(ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(scale);
            ctx.run_ui(input, |ui| {
                ui.add_space(3.5);
                explorer.probe = Some(ExplorerProbe::new(&state));
                explorer.show(ui, &mut state, &mut None);
            })
            .textures_delta
            .clear();
            let measured = explorer.probe.take().unwrap().measurement;
            assert_eq!(measured.focused, Some(i));
            let paint = &measured.rows[&i];
            assert_eq!(paint.bounds, paint.visible_bounds, "index {i} at {scale}");
        }
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    clippy::cast_precision_loss,
    reason = "End-to-end hover preview frame test exercises both list and tree layouts against pixel bounds"
)]
fn wheel_only_hover_preview_follows_rows_in_both_layouts() {
    use super::ChangedFiles;
    use super::test_review::source_changes;
    use super::theme;
    use crate::domain::ExplorerAction;
    use crate::domain::ExplorerLayout;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::Modifiers;
    use eframe::egui::MouseWheelUnit;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::TouchPhase;
    use eframe::egui::vec2;
    for layout in [ExplorerLayout::List, ExplorerLayout::Tree] {
        let names: Vec<String> = (0..24).map(|i| format!("file{i:02}.md")).collect();
        let paths: Vec<&str> = names.iter().map(String::as_str).collect();
        let (_dir, mut state) = source_changes(None, "Sample\n", &paths);
        state
            .configure_explorer(ExplorerAction::Layout(layout), state.view.view_revision)
            .unwrap();
        state
            .configure_explorer(ExplorerAction::HoverPreview(true), state.view.view_revision)
            .unwrap();
        let pinned = state.view.open_tabs.clone();
        let drafts = state.session.drafts.clone();
        let ctx = Context::default();
        theme::configure(&ctx);
        let mut explorer = ChangedFiles::default();
        let mut now = 1.0;
        let mut frame =
            |state: &mut ReviewWindowState, explorer: &mut ChangedFiles, events: Vec<Event>| {
                now += 0.2;
                ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320., 450.))),
                        time: Some(now),
                        events,
                        ..RawInput::default()
                    },
                    |ui| {
                        explorer.probe = Some(ExplorerProbe::new(state));
                        let mut notice = None;
                        explorer.show(ui, state, &mut notice);
                        assert!(notice.is_none(), "{notice:?}");
                    },
                )
                .textures_delta
                .clear();
                explorer.probe.take().unwrap().measurement
            };
        let first = frame(&mut state, &mut explorer, vec![]);
        let row = first.rows.values().nth(2).unwrap();
        let pointer = Pos2::new(
            f32::from(
                i16::try_from(i32::midpoint(
                    row.visible_bounds.left,
                    row.visible_bounds.right,
                ))
                .unwrap(),
            ),
            f32::from(
                i16::try_from(i32::midpoint(
                    row.visible_bounds.top,
                    row.visible_bounds.bottom,
                ))
                .unwrap(),
            ),
        );
        frame(
            &mut state,
            &mut explorer,
            vec![Event::PointerMoved(pointer)],
        );
        frame(&mut state, &mut explorer, vec![]);
        let initial = state.view.selected_file.clone();
        let wheel = |delta| Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., delta),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        };
        let settle = |state: &mut ReviewWindowState,
                      explorer: &mut ChangedFiles,
                      frame: &mut dyn FnMut(
            &mut ReviewWindowState,
            &mut ChangedFiles,
            Vec<Event>,
        ) -> ExplorerMeasurement| {
            let mut result = ExplorerMeasurement::default();
            for _ in 0..12 {
                result = frame(state, explorer, vec![]);
            }
            result
        };
        frame(&mut state, &mut explorer, vec![wheel(-160.)]);
        let after = settle(&mut state, &mut explorer, &mut frame);
        let hovered = after
            .rows
            .iter()
            .find(|(_, row)| {
                let b = row.visible_bounds;
                pointer.y >= b.top as f32 && pointer.y < b.bottom as f32
            })
            .map(|(&i, _)| state.explorer_row(i).unwrap().path)
            .unwrap();
        assert_eq!(state.view.selected_file.as_ref(), Some(&hovered));
        assert_ne!(state.view.selected_file, initial);
        let down = state.view.selected_file.clone();
        frame(&mut state, &mut explorer, vec![wheel(96.)]);
        settle(&mut state, &mut explorer, &mut frame);
        assert_ne!(state.view.selected_file, down);
        assert!(pinned.iter().all(|p| state.view.open_tabs.contains(p)));
        assert_eq!(state.session.drafts, drafts);
        state
            .configure_explorer(
                ExplorerAction::HoverPreview(false),
                state.view.view_revision,
            )
            .unwrap();
        let selected = state.view.selected_file.clone();
        frame(&mut state, &mut explorer, vec![wheel(-160.)]);
        settle(&mut state, &mut explorer, &mut frame);
        assert_eq!(state.view.selected_file, selected);
    }
}
