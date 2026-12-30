use super::repos_activity_job::ReposActivityJob;
use super::repos_activity_timeframe::ReposActivityTimeframe;
use eframe::egui::Context;
use eframe::egui::Id;
use std::collections::HashMap;
use std::path::PathBuf;
use teamy_cancellation::CancellationErrorExt;
use teamy_git_review::operations::RepoActivityEntry;
use teamy_git_review::operations::ReposActivityReport;
use teamy_git_review::operations::ReposActivityRequest;

/// Persistent UI state for the `Repos Activity` shell destination.
#[derive(Debug, Default)]
pub(super) struct ReposActivityState {
    pub(super) timeframe: ReposActivityTimeframe,
    pub(super) dirty_only: bool,
    pub(super) unpushed_only: bool,
    /// Optional explicit scan roots (used in headless tests; empty uses MFT / fallback).
    pub(super) explicit_roots: Vec<PathBuf>,
    pub(super) report: Option<ReposActivityReport>,
    pub(super) error: Option<String>,
    pub(super) status_message: Option<String>,
    pub(super) selected_rows: HashMap<Id, bool>,
    loading: Option<ReposActivityJob>,
    initial_load_started: bool,
}

impl ReposActivityState {
    #[must_use]
    pub(super) const fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    pub(super) fn ensure_initial_load(&mut self, ctx: &Context) {
        if !self.initial_load_started && self.report.is_none() && self.loading.is_none() {
            self.initial_load_started = true;
            self.start_refresh(ctx);
        }
    }

    pub(super) fn start_refresh(&mut self, ctx: &Context) {
        if let Some(previous) = self.loading.take() {
            previous.cancel("restarted repos activity refresh");
        }
        self.initial_load_started = true;
        self.error = None;
        self.status_message = None;
        let request = ReposActivityRequest {
            window: self.timeframe.window(),
            dirty_only: false,
            unpushed_only: false,
            roots: self.explicit_roots.clone(),
            ..ReposActivityRequest::default()
        };
        self.loading = Some(ReposActivityJob::start(ctx.clone(), request));
        ctx.request_repaint();
    }

    pub(super) fn cancel_refresh(&mut self) {
        if let Some(job) = self.loading.take() {
            job.cancel("cancelled by user");
            self.status_message = Some("Refresh cancelled.".to_owned());
        }
    }

    pub(super) fn poll(&mut self) {
        let Some(mut job) = self.loading.take() else {
            return;
        };
        let Some(outcome) = job.try_finish() else {
            self.loading = Some(job);
            return;
        };
        match outcome {
            Ok(report) => {
                self.report = Some(report);
                self.error = None;
                self.status_message = None;
            }
            Err(error) => {
                if error.as_cancellation().is_some() {
                    self.status_message = Some("Refresh cancelled.".to_owned());
                } else {
                    self.error = Some(error.to_string());
                }
            }
        }
    }

    #[must_use]
    pub(super) fn visible_entries(&self) -> Vec<&RepoActivityEntry> {
        let Some(report) = &self.report else {
            return Vec::new();
        };
        report
            .repositories
            .iter()
            .filter(|entry| {
                (!self.dirty_only || entry.dirty.is_dirty)
                    && (!self.unpushed_only || entry.sync.is_unpushed())
            })
            .collect()
    }
}
