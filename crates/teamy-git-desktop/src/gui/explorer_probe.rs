use super::AttachedReviewSession;
use super::ReviewWindowState;
use crate::domain::FileFilter;
use crate::domain::RepoRelativePath;
use crate::domain::WindowId;
use crate::operations::ExplorerBounds;
use crate::operations::ExplorerItems;
use crate::operations::ExplorerMeasurement;
use crate::operations::ExplorerPage;
use crate::operations::ExplorerRowsOperation;
use crate::operations::ExplorerViewport;
use crate::operations::RowPaint;
use crate::window_ipc::ReviewIdentity;
use crate::window_ipc::WindowRpcErrorKind as Kind;
use crate::window_ipc::WindowRpcResponse as Response;
use eframe::egui::Rect;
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

pub(super) struct PaintedRow<'a> {
    pub path: &'a RepoRelativePath,
    pub folder: bool,
    pub rect: Rect,
    pub focused: bool,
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

    pub(super) fn visible_bounds(ui: &Ui, rect: Rect) -> Option<ExplorerBounds> {
        let intersection = rect
            .intersect(ui.clip_rect())
            .intersect(ui.ctx().viewport_rect());
        let pixels = bounds(intersection, ui.ctx().pixels_per_point());
        (pixels.left < pixels.right && pixels.top < pixels.bottom).then_some(pixels)
    }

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
        if row.focused {
            self.measurement.focused = Some(index);
        }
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
