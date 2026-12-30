use super::AttachedReviewSession;
use super::ReviewWindowState;
use super::game_test_dialog_action::GameTestDialogAction;
use super::game_test_executor::GameTestExecutor;
use super::game_test_run_event::GameTestRunEvent;
use super::game_test_run_handle::GameTestRunHandle;
use super::sfm_game_test_executor::SfmGameTestExecutor;
use super::theme;
use cloud_terrastodon_ui_shell::shell_checkbox::ShellCheckbox;
use eframe::egui::Button;
use eframe::egui::Color32;
use eframe::egui::ComboBox;
use eframe::egui::Context;
use eframe::egui::CornerRadius;
use eframe::egui::Frame;
use eframe::egui::Margin;
use eframe::egui::RichText;
use eframe::egui::ScrollArea;
use eframe::egui::Stroke;
use eframe::egui::TextEdit;
use eframe::egui::TextStyle;
use eframe::egui::Ui;
use std::sync::Arc;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::TryRecvError;
use std::thread;
use std::time::Duration;
use teamy_git_review::test_run::GameTestKeepOpen;
use teamy_git_review::test_run::GameTestRunnerMode;
use teamy_git_review::test_run::ReviewedRevision;
use teamy_git_review::test_run::SfmProvider;
use teamy_git_review::test_run::TestDiscovery;
use teamy_git_review::test_run::TestOutcome;
use teamy_git_review::test_run::TestOutputLine;
use teamy_git_review::test_run::TestPlan;
use teamy_git_review::test_run::TestReceipt;
use teamy_git_review::test_run::WORKING_TREE_DIFFERS_WARNING;
use teamy_git_review::test_run::strip_windows_verbatim_prefix;
use teamy_git_review::test_run::validate_filter;

#[derive(Debug)]
pub(super) struct GameTestPanel {
    revision: ReviewedRevision,
    executor: Arc<dyn GameTestExecutor>,
    discovery_rx: Option<Receiver<Result<TestPlan, String>>>,
    plan: Option<Result<TestPlan, String>>,
    filter_input: String,
    keep_open: bool,
    active_run: Option<GameTestRunHandle>,
    output_lines: Vec<TestOutputLine>,
    output_buffer: String,
    last_receipt: Option<TestReceipt>,
    run_error: Option<String>,
}

impl GameTestPanel {
    fn from_discovery_channel(
        revision: ReviewedRevision,
        executor: Arc<dyn GameTestExecutor>,
        discovery_rx: Receiver<Result<TestPlan, String>>,
    ) -> Self {
        Self {
            revision,
            executor,
            discovery_rx: Some(discovery_rx),
            plan: None,
            filter_input: String::new(),
            keep_open: false,
            active_run: None,
            output_lines: Vec::new(),
            output_buffer: String::new(),
            last_receipt: None,
            run_error: None,
        }
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.discovery_rx {
            match rx.try_recv() {
                Ok(result) => {
                    if let Ok(plan) = &result {
                        self.filter_input = plan.filter.clone().unwrap_or_default();
                    }
                    self.plan = Some(result);
                    self.discovery_rx = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.plan = Some(Err("Test discovery stopped before returning a plan".into()));
                    self.discovery_rx = None;
                }
            }
        }

        let mut finish_outcome: Option<Result<TestReceipt, String>> = None;
        if let Some(run) = &mut self.active_run {
            loop {
                match run.event_rx.try_recv() {
                    Ok(GameTestRunEvent::Output(line)) => {
                        if !self.output_buffer.is_empty() {
                            self.output_buffer.push('\n');
                        }
                        self.output_buffer.push_str(&line.text);
                        self.output_lines.push(line);
                    }
                    Ok(GameTestRunEvent::Finished(result)) => {
                        finish_outcome = Some(*result);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        finish_outcome = Some(Err(
                            "GameTest runner stopped before returning a receipt".into(),
                        ));
                        break;
                    }
                }
            }
        }

        if let Some(outcome) = finish_outcome {
            self.active_run = None;
            match outcome {
                Ok(receipt) => {
                    if self.output_lines.is_empty() && !receipt.output.is_empty() {
                        self.output_buffer = receipt.output_text();
                        self.output_lines.clone_from(&receipt.output);
                    }
                    self.last_receipt = Some(receipt);
                    self.run_error = None;
                }
                Err(error) => {
                    self.run_error = Some(error);
                }
            }
        }
    }

    fn start_run(&mut self, ctx: &Context, discovery: &TestDiscovery, mode: GameTestRunnerMode) {
        let filter = match validate_filter(&self.filter_input) {
            Ok(valid) => valid,
            Err(error) => {
                self.run_error = Some(error.to_string());
                return;
            }
        };
        let keep_open = (mode == GameTestRunnerMode::Client && self.keep_open)
            .then_some(GameTestKeepOpen::Forever);
        self.output_lines.clear();
        self.output_buffer.clear();
        self.last_receipt = None;
        self.run_error = None;
        match GameTestRunHandle::start(
            ctx.clone(),
            Arc::clone(&self.executor),
            discovery.clone(),
            filter,
            mode,
            keep_open,
        ) {
            Ok(handle) => {
                self.active_run = Some(handle);
                ctx.request_repaint();
            }
            Err(error) => {
                self.run_error = Some(format!("Cannot start GameTest runner: {error}"));
            }
        }
    }

    fn show_modal(&mut self, ctx: &Context, unchanged: bool) -> GameTestDialogAction {
        self.poll();
        let mut close = false;
        let mut recheck = false;
        let mut launch_request: Option<(TestDiscovery, GameTestRunnerMode)> = None;
        let mut cancel_active = false;

        let modal = theme::picker_modal(ctx, "game-test-plan").show(ctx, |ui| {
            ui.set_max_width((ctx.viewport_rect().width() - 60.).clamp(320., 780.));
            ui.heading("GameTests");
            ui.label(self.revision.path.file_name());
            ui.monospace(format!(
                "Updated · {} · blob {}",
                self.revision.head,
                self.revision.blob.short()
            ));
            ui.add_space(4.0);

            if !unchanged {
                ui.colored_label(
                    theme::palette(ui).warning_color(),
                    "Review selection changed. Recheck this file.",
                );
            }

            let is_running = self.active_run.is_some();
            if is_running {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }

            match &self.plan {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Checking the reviewed source and SFM test catalog…");
                    });
                }
                Some(Err(error)) => {
                    ui.colored_label(theme::palette(ui).error_color(), error.as_str());
                }
                Some(Ok(plan)) => {
                    let discovery = plan.discovery.clone();
                    ScrollArea::vertical()
                        .id_salt("game-test-modal-body")
                        .max_height((ctx.viewport_rect().height() * 0.64).max(260.0))
                        .show(ui, |ui| {
                            self.show_plan_body(
                                ui,
                                &discovery,
                                unchanged,
                                &mut launch_request,
                                &mut cancel_active,
                            );
                        });
                }
            }

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let can_recheck = self.plan.is_some() && self.active_run.is_none();
                if ui
                    .add_enabled(can_recheck, Button::new("Recheck"))
                    .clicked()
                {
                    recheck = true;
                }
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        });

        if cancel_active && let Some(run) = &mut self.active_run {
            run.request_cancel("cancelled from GameTests modal");
        }
        if let Some((discovery, mode)) = launch_request {
            self.start_run(ctx, &discovery, mode);
        }

        if close || modal.should_close() {
            GameTestDialogAction::Close
        } else if recheck {
            GameTestDialogAction::Recheck
        } else {
            GameTestDialogAction::None
        }
    }

    fn show_plan_body(
        &mut self,
        ui: &mut Ui,
        discovery: &TestDiscovery,
        unchanged: bool,
        launch_request: &mut Option<(TestDiscovery, GameTestRunnerMode)>,
        cancel_active: &mut bool,
    ) {
        let palette = theme::palette(ui);
        let is_running = self.active_run.is_some();

        ui.monospace(&discovery.projection);
        if discovery.working_tree_differs {
            ui.colored_label(palette.warning_color(), WORKING_TREE_DIFFERS_WARNING);
        } else {
            ui.label(theme::secondary("Working tree matches reviewed blob"));
        }

        if let Some(reason) = &discovery.blocked_reason {
            ui.add_space(4.0);
            ui.colored_label(palette.error_color(), reason.as_str());
        }

        ui.add_space(6.0);
        self.show_filter_controls(ui, discovery, is_running);

        ui.add_space(8.0);
        let filter_check = validate_filter(&self.filter_input);
        let disabled_reason = if !unchanged {
            Some("Review selection changed. Recheck this file.")
        } else if let Some(reason) = &discovery.blocked_reason {
            Some(reason.as_str())
        } else if is_running {
            Some("A GameTest run is already in progress")
        } else if filter_check.is_err() {
            Some("Enter a test filter selector to run")
        } else {
            None
        };
        let can_launch = disabled_reason.is_none();

        ui.horizontal_wrapped(|ui| {
            let server_button = if can_launch {
                Button::new(
                    RichText::new("Run GameTest (Server)").color(palette.accent_ink_color()),
                )
                .fill(palette.accent_color())
                .stroke(Stroke::NONE)
            } else {
                Button::new("Run GameTest (Server)")
            };
            let server_resp = ui
                .add_enabled(can_launch, server_button)
                .on_hover_text(
                    "Run headless in dedicated game-test server (no window or focus steal)",
                )
                .on_disabled_hover_text(disabled_reason.unwrap_or_default());
            if server_resp.clicked() {
                *launch_request = Some((discovery.clone(), GameTestRunnerMode::Server));
            }

            let client_resp = ui
                .add_enabled(can_launch, Button::new("Run in Client"))
                .on_hover_text("Run in an integrated Minecraft client window")
                .on_disabled_hover_text(disabled_reason.unwrap_or_default());
            if client_resp.clicked() {
                *launch_request = Some((discovery.clone(), GameTestRunnerMode::Client));
            }

            ui.add_enabled(
                !is_running,
                ShellCheckbox::new(&mut self.keep_open, "Keep open"),
            )
            .on_hover_text("Keep the integrated client open after tests pass (--keep-open)");
        });

        ui.add_space(4.0);
        show_source_evidence(ui, discovery);

        self.show_run_status(ui, cancel_active);
        self.show_output_log(ui, is_running);
    }

    fn show_filter_controls(&mut self, ui: &mut Ui, discovery: &TestDiscovery, is_running: bool) {
        let palette = theme::palette(ui);
        if !discovery.tests.is_empty() {
            let count = discovery.tests.len();
            let count_label = if count == 1 {
                "1 test candidate".to_owned()
            } else {
                format!("{count} test candidates")
            };
            ui.label(count_label);

            let all_matching = discovery.default_filter();
            let selected_label = if discovery.tests.len() > 1
                && all_matching.as_deref() == Some(self.filter_input.trim())
            {
                format!("Run all matching ({count})")
            } else if let Some(found) = discovery
                .tests
                .iter()
                .find(|case| case.id == self.filter_input.trim())
            {
                found.id.clone()
            } else if self.filter_input.trim().is_empty() {
                "Choose a test".to_owned()
            } else {
                "Custom filter".to_owned()
            };

            ui.add_enabled_ui(!is_running, |ui| {
                ComboBox::from_id_salt("test-case")
                    .selected_text(selected_label)
                    .width(ui.available_width().min(660.))
                    .show_ui(ui, |ui| {
                        if let Some(all_filter) = &all_matching
                            && discovery.tests.len() > 1
                            && ui
                                .selectable_label(
                                    self.filter_input.trim() == all_filter.as_str(),
                                    format!("Run all matching ({count})"),
                                )
                                .clicked()
                        {
                            self.filter_input.clone_from(all_filter);
                        }
                        for test in &discovery.tests {
                            if ui
                                .selectable_label(self.filter_input.trim() == test.id, &test.id)
                                .clicked()
                            {
                                self.filter_input.clone_from(&test.id);
                            }
                        }
                    });
            });

            ui.horizontal_wrapped(|ui| {
                let copy_value = self.filter_input.trim();
                if ui
                    .add_enabled(!copy_value.is_empty(), Button::new("Copy test ID"))
                    .clicked()
                {
                    ui.ctx().copy_text(copy_value.to_owned());
                }
                if let Some(test) = discovery.tests.iter().find(|t| t.id == copy_value) {
                    ui.weak(&test.evidence);
                }
            });
        } else if discovery.blocked_reason.is_none() {
            ui.colored_label(
                palette.warning_color(),
                "Dynamic generator has no historical log entries — enter a filter selector to run.",
            );
        }

        ui.horizontal(|ui| {
            ui.label("Filter:");
            ui.add_enabled(
                !is_running,
                TextEdit::singleline(&mut self.filter_input)
                    .hint_text("e.g. sfm:my_test or sfm:prefix_*")
                    .desired_width(f32::INFINITY),
            );
        });
    }

    fn show_run_status(&mut self, ui: &mut Ui, cancel_active: &mut bool) {
        let palette = theme::palette(ui);
        if let Some(run) = &self.active_run {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(format!("Running {} · {}", run.mode.label(), run.filter));
                ui.monospace(format!("{:5.1}s", run.started_at.elapsed().as_secs_f32()));
                let cancel_label = if run.cancel_requested {
                    "Cancelling…"
                } else {
                    "Cancel"
                };
                if ui
                    .add_enabled(!run.cancel_requested, Button::new(cancel_label))
                    .clicked()
                {
                    *cancel_active = true;
                }
            });
        } else if let Some(receipt) = &self.last_receipt {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let badge_color = match receipt.status {
                    TestOutcome::Passed => palette.added_color(),
                    TestOutcome::Failed => palette.error_color(),
                    TestOutcome::Cancelled => palette.warning_color(),
                };
                show_status_badge(ui, receipt.status.label(), badge_color);
                let exit_label = receipt
                    .exit_code
                    .map_or_else(|| "stopped".to_owned(), |code| format!("exit {code}"));
                ui.monospace(exit_label);
                ui.monospace(format_duration_ms(receipt.duration_ms));
                ui.weak(receipt.mode.label());
            });
            ui.weak(receipt.invocation.display_command());
        }

        if let Some(error) = &self.run_error {
            ui.add_space(4.0);
            ui.colored_label(palette.error_color(), error.as_str());
        }
    }

    fn show_output_log(&self, ui: &mut Ui, is_running: bool) {
        if !is_running && self.output_lines.is_empty() && self.last_receipt.is_none() {
            return;
        }
        let palette = theme::palette(ui);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.strong("Output");
            ui.weak(format!("({} lines)", self.output_lines.len()));
            if ui
                .add_enabled(!self.output_buffer.is_empty(), Button::new("Copy output"))
                .clicked()
            {
                ui.ctx().copy_text(self.output_buffer.clone());
            }
        });
        Frame::new()
            .fill(palette.subtle_card_color())
            .stroke(Stroke::new(1.0, palette.line_color()))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(6))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("game-test-output-log")
                    .max_height(200.0)
                    .stick_to_bottom(is_running)
                    .show(ui, |ui| {
                        if self.output_buffer.is_empty() {
                            ui.weak(if is_running {
                                "Waiting for sfm output…"
                            } else {
                                "No output captured."
                            });
                        } else {
                            let mut read_only = self.output_buffer.as_str();
                            ui.add(
                                TextEdit::multiline(&mut read_only)
                                    .font(TextStyle::Monospace)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(7),
                            );
                        }
                    });
            });
    }
}

fn show_status_badge(ui: &mut Ui, label: &str, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(label).color(color).strong());
        });
}

fn format_duration_ms(duration_ms: u64) -> String {
    if duration_ms < 1_000 {
        format!("{duration_ms}ms")
    } else {
        let whole_seconds = duration_ms / 1_000;
        let tenths = (duration_ms % 1_000) / 100;
        format!("{whole_seconds}.{tenths}s")
    }
}

fn show_source_evidence(ui: &mut Ui, discovery: &TestDiscovery) {
    ui.collapsing("Source evidence", |ui| {
        ui.label(format!(
            "Repo root: {}",
            strip_windows_verbatim_prefix(&discovery.repo_root)
        ));
        ui.label(format!(
            "Project root: {}",
            strip_windows_verbatim_prefix(&discovery.project_root)
        ));
        let cli_display = discovery.sfm_executable.as_deref().map_or_else(
            || "Not found on PATH".to_owned(),
            strip_windows_verbatim_prefix,
        );
        ui.label(format!("SFM CLI: {cli_display}"));
        ui.monospace(format!("Reviewed SHA-256  {}", discovery.reviewed_sha256));
        ui.monospace(format!("Working SHA-256   {}", discovery.working_sha256));
        ui.monospace(format!("Toolchain SHA-256 {}", discovery.toolchain_sha256));
        for entry in &discovery.catalog_entries {
            ui.monospace(entry);
        }
        for log in &discovery.logs {
            ui.monospace(log);
        }
    });
}

impl ReviewWindowState {
    pub(super) fn game_test_revision(&self) -> Option<ReviewedRevision> {
        self.session.source.folders.as_ref()?;
        let file = self.current_file()?;
        if !SfmProvider::accepts(&file.path) {
            return None;
        }
        Some(ReviewedRevision {
            session: self.session.session_id.clone(),
            head: self.session.comparison.head.clone(),
            path: file.path.clone(),
            blob: file.head_blob_id.clone()?,
        })
    }
}

impl AttachedReviewSession {
    pub(super) fn show_game_tests(&mut self, notice: &mut Option<String>) {
        let Some(revision) = self.state.game_test_revision() else {
            *notice = Some("Open an updated GameTest source file in an SFM folder review".into());
            return;
        };
        let executor: Arc<dyn GameTestExecutor> = Arc::new(SfmGameTestExecutor);
        let worker_executor = Arc::clone(&executor);
        let (tx, rx) = mpsc::channel();
        let store = self.state.store.clone();
        let ctx = self.ctx.clone();
        let pin = revision.clone();
        let task = thread::Builder::new()
            .name("teamy-git-test-catalog".into())
            .spawn(move || {
                let plan = worker_executor
                    .plan(&store, &pin)
                    .map_err(|error| format!("{error:#}"));
                let _ = tx.send(plan);
                ctx.request_repaint();
            });
        if let Err(error) = task {
            *notice = Some(format!("Cannot inspect tests. {error}"));
            return;
        }
        self.game_tests = Some(GameTestPanel::from_discovery_channel(
            revision, executor, rx,
        ));
    }

    pub(super) fn test_dialog(&mut self, notice: &mut Option<String>) {
        let Some(panel) = &mut self.game_tests else {
            return;
        };
        let unchanged = self.state.game_test_revision().as_ref() == Some(&panel.revision);
        match panel.show_modal(&self.ctx, unchanged) {
            GameTestDialogAction::None => {}
            GameTestDialogAction::Close => {
                self.game_tests = None;
            }
            GameTestDialogAction::Recheck => {
                self.show_game_tests(notice);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::BlobId;
    use crate::domain::GitObjectId;
    use crate::domain::RepoRelativePath;
    use crate::domain::SessionId;
    use eframe::egui::Event;
    use eframe::egui::FullOutput;
    use eframe::egui::Modifiers;
    use eframe::egui::PointerButton;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::Rect;
    use eframe::egui::Shape;
    use eframe::egui::Vec2;
    use eframe::egui::ViewportId;
    use eframe::egui::vec2;
    use std::path::Path;
    use std::sync::Mutex;
    use teamy_cancellation::CancellationScope;
    use teamy_git_review::store::SessionStore;
    use teamy_git_review::test_run::TestCase;
    use teamy_git_review::test_run::TestInvocation;
    use teamy_git_review::test_run::TestOutputStream;

    #[derive(Debug, Clone)]
    struct RecordedLaunch {
        filter: String,
        mode: GameTestRunnerMode,
        keep_open: Option<GameTestKeepOpen>,
    }

    #[derive(Debug)]
    enum FakeBehavior {
        WaitForCancel,
        Finish {
            status: TestOutcome,
            exit_code: Option<i32>,
            lines: Vec<TestOutputLine>,
        },
    }

    #[derive(Debug)]
    struct FakeExecutor {
        behavior: Mutex<FakeBehavior>,
        launches: Mutex<Vec<RecordedLaunch>>,
    }

    impl FakeExecutor {
        fn new(behavior: FakeBehavior) -> Self {
            Self {
                behavior: Mutex::new(behavior),
                launches: Mutex::new(Vec::new()),
            }
        }

        fn set_behavior(&self, behavior: FakeBehavior) {
            *self.behavior.lock().unwrap() = behavior;
        }
    }

    impl GameTestExecutor for FakeExecutor {
        fn plan(
            &self,
            _store: &SessionStore,
            _revision: &ReviewedRevision,
        ) -> eyre::Result<TestPlan> {
            eyre::bail!("plan not used directly in modal test");
        }

        fn run(
            &self,
            discovery: &TestDiscovery,
            filter: &str,
            mode: GameTestRunnerMode,
            keep_open: Option<GameTestKeepOpen>,
            cancel: &CancellationScope,
            on_output: &mut dyn FnMut(TestOutputLine),
        ) -> eyre::Result<TestReceipt> {
            self.launches.lock().unwrap().push(RecordedLaunch {
                filter: filter.to_owned(),
                mode,
                keep_open: keep_open.clone(),
            });
            let invocation = SfmProvider::build_invocation(
                Path::new("sfm.exe"),
                &discovery.projection,
                Path::new(&discovery.repo_root),
                filter,
                mode,
                keep_open.as_ref(),
            )?;
            let wait_for_cancel =
                matches!(*self.behavior.lock().unwrap(), FakeBehavior::WaitForCancel);
            if wait_for_cancel {
                let first = TestOutputLine {
                    stream: TestOutputStream::Stdout,
                    text: "Starting headless GameTest server...".to_owned(),
                };
                on_output(first.clone());
                let second = TestOutputLine {
                    stream: TestOutputStream::Stderr,
                    text: "Loading projection sfm-4.35.0/mc-26.1.2".to_owned(),
                };
                on_output(second.clone());
                while !cancel.is_cancelled() {
                    thread::sleep(Duration::from_millis(10));
                }
                return Ok(TestReceipt {
                    revision: discovery.revision.clone(),
                    projection: discovery.projection.clone(),
                    repo_root: discovery.repo_root.clone(),
                    filter: filter.to_owned(),
                    mode,
                    keep_open,
                    working_tree_differs: discovery.working_tree_differs,
                    invocation,
                    status: TestOutcome::Cancelled,
                    exit_code: None,
                    duration_ms: 150,
                    output: vec![first, second],
                });
            }

            let (status, exit_code, lines) = match &*self.behavior.lock().unwrap() {
                FakeBehavior::Finish {
                    status,
                    exit_code,
                    lines,
                } => (*status, *exit_code, lines.clone()),
                FakeBehavior::WaitForCancel => unreachable!(),
            };
            for line in &lines {
                on_output(line.clone());
            }
            Ok(TestReceipt {
                revision: discovery.revision.clone(),
                projection: discovery.projection.clone(),
                repo_root: discovery.repo_root.clone(),
                filter: filter.to_owned(),
                mode,
                keep_open,
                working_tree_differs: discovery.working_tree_differs,
                invocation,
                status,
                exit_code,
                duration_ms: 1420,
                output: lines,
            })
        }
    }

    struct ModalHarness {
        ctx: Context,
        panel: GameTestPanel,
        size: Vec2,
    }

    impl ModalHarness {
        fn new(plan: TestPlan, executor: Arc<FakeExecutor>) -> Self {
            let ctx = Context::default();
            theme::configure(&ctx);
            let (tx, rx) = mpsc::channel();
            let revision = plan.discovery.revision.clone();
            tx.send(Ok(plan)).unwrap();
            let panel = GameTestPanel::from_discovery_channel(revision, executor, rx);
            Self {
                ctx,
                panel,
                size: vec2(960., 760.),
            }
        }

        fn frame(&mut self, events: Vec<Event>) -> (FullOutput, GameTestDialogAction) {
            let rect = Rect::from_min_size(Pos2::ZERO, self.size);
            let mut input = RawInput {
                events,
                screen_rect: Some(rect),
                ..RawInput::default()
            };
            let viewport = input.viewports.entry(ViewportId::ROOT).or_default();
            viewport.native_pixels_per_point = Some(1.0);
            viewport.inner_rect = Some(rect);
            viewport.focused = Some(true);
            let mut action = GameTestDialogAction::None;
            let mut output = self.ctx.run_ui(input, |ui| {
                action = self.panel.show_modal(ui.ctx(), true);
            });
            output.textures_delta.clear();
            (output, action)
        }

        fn collect_shape_texts(shape: &Shape, out: &mut Vec<String>) {
            match shape {
                Shape::Text(text) => out.push(text.galley.text().to_owned()),
                Shape::Vec(children) => {
                    for child in children {
                        Self::collect_shape_texts(child, out);
                    }
                }
                _ => {}
            }
        }

        fn find_shape_text_pos(shape: &Shape, clip_rect: Rect, needle: &str) -> Option<Pos2> {
            match shape {
                Shape::Text(text) if text.galley.text().contains(needle) => {
                    let pos = text.pos + text.galley.rect.center().to_vec2();
                    clip_rect.contains(pos).then_some(pos)
                }
                Shape::Vec(children) => children
                    .iter()
                    .find_map(|child| Self::find_shape_text_pos(child, clip_rect, needle)),
                _ => None,
            }
        }

        fn visible_texts(&mut self) -> Vec<String> {
            self.frame(vec![]);
            let (output, _) = self.frame(vec![]);
            let mut texts = Vec::new();
            for clipped in &output.shapes {
                Self::collect_shape_texts(&clipped.shape, &mut texts);
            }
            texts
        }

        fn text_pos(&mut self, needle: &str) -> Pos2 {
            self.frame(vec![]);
            let (output, _) = self.frame(vec![]);
            output
                .shapes
                .iter()
                .find_map(|clipped| {
                    Self::find_shape_text_pos(&clipped.shape, clipped.clip_rect, needle)
                })
                .unwrap_or_else(|| panic!("missing visible label {needle:?}"))
        }

        fn click(&mut self, label: &str) {
            let pos = self.text_pos(label);
            let pointer = |pressed| {
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]
            };
            self.frame(pointer(true));
            self.frame(pointer(false));
        }

        fn wait_until(&mut self, mut predicate: impl FnMut(&mut Self) -> bool) {
            for _ in 0..100 {
                self.frame(vec![]);
                if predicate(self) {
                    return;
                }
                thread::sleep(Duration::from_millis(15));
            }
            panic!("timed out waiting for modal state transition");
        }
    }

    fn sample_plan(working_tree_differs: bool, with_candidates: bool) -> TestPlan {
        let revision = ReviewedRevision {
            session: SessionId::parse("demo").unwrap(),
            head: GitObjectId::parse("a".repeat(40)).unwrap(),
            blob: BlobId::parse("b".repeat(40)).unwrap(),
            path: RepoRelativePath::parse("gametest/java/example/SampleGameTest.java").unwrap(),
        };
        let tests = if with_candidates {
            vec![
                TestCase {
                    id: "sfm:direct_cached_provider_appearance_removal_replacement".to_owned(),
                    evidence: "Historical generator output · runGameTest/logs/latest.log"
                        .to_owned(),
                },
                TestCase {
                    id: "sfm:second_case".to_owned(),
                    evidence: "Historical generator output · runGameTest/logs/latest.log"
                        .to_owned(),
                },
            ]
        } else {
            Vec::new()
        };
        let default_filter = with_candidates.then(|| {
            "sfm:direct_cached_provider_appearance_removal_replacement,sfm:second_case".to_owned()
        });
        let discovery = TestDiscovery {
            provider: "sfm".to_owned(),
            revision,
            projection: "sfm-4.35.0/mc-26.1.2".to_owned(),
            repo_root: r"\\?\C:\Work\sfm-repo".to_owned(),
            project_root:
                r"\\?\C:\Work\sfm-repo\platform\minecraft\projections\sfm-4.35.0\mc-26.1.2"
                    .to_owned(),
            toolchain_sha256: "0".repeat(64),
            reviewed_sha256: "1".repeat(64),
            working_sha256: if working_tree_differs {
                "2".repeat(64)
            } else {
                "1".repeat(64)
            },
            working_tree_differs,
            sfm_executable: Some(r"\\?\C:\Tools\bin\sfm.exe".to_owned()),
            catalog_entries: vec!["dynamic:example.SampleGameTest".to_owned()],
            tests,
            logs: vec!["runGameTest/logs/latest.log".to_owned()],
            warnings: if working_tree_differs {
                vec![WORKING_TREE_DIFFERS_WARNING.to_owned()]
            } else {
                Vec::new()
            },
            blocked_reason: None,
        };
        TestPlan {
            discovery,
            filter: default_filter.clone(),
            mode: GameTestRunnerMode::Server,
            keep_open: None,
            invocation: default_filter.map(|filter| TestInvocation {
                program: "sfm.exe".to_owned(),
                args: vec!["game-test".to_owned(), "run-server".to_owned(), filter],
                working_dir: r"C:\Work\sfm-repo".to_owned(),
            }),
            next_step: "Ready".to_owned(),
            can_run: with_candidates,
        }
    }

    #[test]
    fn headless_modal_enables_run_buttons_streams_output_cancels_and_renders_pass_fail() {
        let executor = Arc::new(FakeExecutor::new(FakeBehavior::WaitForCancel));
        let mut harness = ModalHarness::new(sample_plan(true, true), Arc::clone(&executor));

        // 1. Initial load: amber working-tree warning renders, and Run buttons are ENABLED.
        let initial_texts = harness.visible_texts();
        assert!(
            initial_texts
                .iter()
                .any(|t| t.contains(WORKING_TREE_DIFFERS_WARNING)),
            "expected amber working-tree warning in {initial_texts:?}"
        );
        assert!(initial_texts.iter().any(|t| t == "Run GameTest (Server)"));
        assert!(initial_texts.iter().any(|t| t == "Run in Client"));

        // 2. Click "Run GameTest (Server)" -> starts non-blocking run, streams output, shows Cancel.
        harness.click("Run GameTest (Server)");
        assert!(
            harness.panel.active_run.is_some(),
            "Run GameTest (Server) button must be enabled and launch a run"
        );
        harness.wait_until(|h| h.panel.output_lines.len() == 2);
        let running_texts = harness.visible_texts();
        assert!(
            running_texts
                .iter()
                .any(|t| t.contains("Starting headless GameTest server...")),
            "expected streamed stdout in {running_texts:?}"
        );
        assert!(running_texts.iter().any(|t| t == "Cancel"));
        assert!(running_texts.iter().any(|t| t == "Copy output"));

        // 3. Click "Cancel" -> kills/cancels run and renders Cancelled badge.
        harness.click("Cancel");
        harness.wait_until(|h| h.panel.active_run.is_none() && h.panel.last_receipt.is_some());
        assert_eq!(
            harness.panel.last_receipt.as_ref().unwrap().status,
            TestOutcome::Cancelled
        );
        let cancelled_texts = harness.visible_texts();
        assert!(cancelled_texts.iter().any(|t| t == "Cancelled"));

        // 4. Toggle "Keep open" ShellCheckbox and click "Run in Client" -> passes with receipt.
        executor.set_behavior(FakeBehavior::Finish {
            status: TestOutcome::Passed,
            exit_code: Some(0),
            lines: vec![TestOutputLine {
                stream: TestOutputStream::Stdout,
                text: "All 2 SFM GameTests passed".to_owned(),
            }],
        });
        harness.click("Keep open");
        assert!(harness.panel.keep_open);
        harness.click("Run in Client");
        harness.wait_until(|h| h.panel.active_run.is_none() && h.panel.last_receipt.is_some());
        let passed_texts = harness.visible_texts();
        assert!(passed_texts.iter().any(|t| t == "Passed"));
        assert!(passed_texts.iter().any(|t| t == "exit 0"));
        assert!(
            passed_texts
                .iter()
                .any(|t| t.contains("All 2 SFM GameTests passed"))
        );

        let launches = executor.launches.lock().unwrap();
        assert_eq!(launches.len(), 2);
        assert_eq!(launches[0].mode, GameTestRunnerMode::Server);
        assert_eq!(launches[0].keep_open, None);
        assert_eq!(launches[1].mode, GameTestRunnerMode::Client);
        assert_eq!(launches[1].keep_open, Some(GameTestKeepOpen::Forever));
        drop(launches);

        // 5. Run a failing test -> renders Failed badge + exit 1.
        executor.set_behavior(FakeBehavior::Finish {
            status: TestOutcome::Failed,
            exit_code: Some(1),
            lines: vec![TestOutputLine {
                stream: TestOutputStream::Stderr,
                text: "AssertionError: expected cable cache refresh".to_owned(),
            }],
        });
        harness.click("Run GameTest (Server)");
        harness.wait_until(|h| h.panel.active_run.is_none() && h.panel.last_receipt.is_some());
        let failed_texts = harness.visible_texts();
        assert!(failed_texts.iter().any(|t| t == "Failed"));
        assert!(failed_texts.iter().any(|t| t == "exit 1"));
        assert!(
            failed_texts
                .iter()
                .any(|t| t.contains("AssertionError: expected cable cache refresh"))
        );

        // 6. Expand Source evidence and verify \\?\ verbatim prefix is stripped.
        harness.click("Source evidence");
        let evidence_texts = harness.visible_texts();
        assert!(
            evidence_texts
                .iter()
                .any(|t| t.contains(r"C:\Work\sfm-repo")),
            "expected stripped repo root in {evidence_texts:?}"
        );
        assert!(
            evidence_texts.iter().all(|t| !t.contains(r"\\?\")),
            "unexpected verbatim prefix in {evidence_texts:?}"
        );
    }

    #[test]
    fn headless_modal_allows_custom_filter_when_dynamic_generator_has_no_historical_logs() {
        let executor = Arc::new(FakeExecutor::new(FakeBehavior::Finish {
            status: TestOutcome::Passed,
            exit_code: Some(0),
            lines: vec![TestOutputLine {
                stream: TestOutputStream::Stdout,
                text: "PASSED custom filter".to_owned(),
            }],
        }));
        let mut harness = ModalHarness::new(sample_plan(false, false), Arc::clone(&executor));

        // Empty filter initially disables launching.
        harness.click("Run GameTest (Server)");
        assert!(harness.panel.active_run.is_none());
        assert!(harness.panel.last_receipt.is_none());

        // Typing a custom filter enables launching immediately.
        harness.panel.filter_input = "sfm:direct_cached_*".to_owned();
        harness.click("Run GameTest (Server)");
        harness.wait_until(|h| h.panel.active_run.is_none() && h.panel.last_receipt.is_some());
        assert_eq!(
            harness.panel.last_receipt.as_ref().unwrap().status,
            TestOutcome::Passed
        );
        assert_eq!(
            executor.launches.lock().unwrap()[0].filter,
            "sfm:direct_cached_*"
        );
    }
}
