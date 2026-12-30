use super::ReviewGuiApp;
use super::ReviewIcon;
use super::repos_activity_timeframe::ReposActivityTimeframe;
use super::teamy_git_repo_activity_action::TeamyGitRepoActivityAction;
use super::teamy_git_repo_activity_row::TeamyGitRepoActivityRow;
use super::teamy_git_repo_activity_row_details::TeamyGitRepoActivityRowDetails;
use super::teamy_git_route::TeamyGitRoute;
use super::theme;
use crate::domain::LauncherMode;
use cloud_terrastodon_ui_shell::reflected_table::ReflectedTable;
use cloud_terrastodon_ui_shell::reflected_table_column::ReflectedTableColumn;
use cloud_terrastodon_ui_shell::reflected_value::ReflectedValue;
use cloud_terrastodon_ui_shell::reflected_value_presentation::ReflectedValuePresentation;
use cloud_terrastodon_ui_shell::shell_checkbox::ShellCheckbox;
use cloud_terrastodon_ui_shell::shell_icon::ShellIcon;
use eframe::egui::Align;
use eframe::egui::Color32;
use eframe::egui::Frame;
use eframe::egui::Id;
use eframe::egui::Key;
use eframe::egui::Layout;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::Painter;
use eframe::egui::Rect;
use eframe::egui::RichText;
use eframe::egui::Stroke;
use eframe::egui::Ui;
use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

fn paint_repo_row_icon(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::Folder.paint(painter, rect, color);
}

fn paint_worktree_row_icon(painter: &Painter, rect: Rect, color: Color32) {
    ReviewIcon::Branch.paint(painter, rect, color);
}

fn repo_icon(_ui: &Ui, row: ReflectedValue<'_>) -> Option<ShellIcon> {
    let entry = row.get::<TeamyGitRepoActivityRow>()?;
    Some(ShellIcon::from_vector(if entry.is_worktree {
        paint_worktree_row_icon
    } else {
        paint_repo_row_icon
    }))
}

fn render_status_cell(ui: &mut Ui, value: ReflectedValue<'_>) {
    let Some(status) = value.get::<String>() else {
        return;
    };
    let palette = theme::palette(ui);
    if status == "Clean" {
        ui.label(RichText::new("Clean").color(palette.added_color()));
    } else {
        ui.label(RichText::new(status).color(palette.warning_color()));
    }
}

fn render_sync_cell(ui: &mut Ui, value: ReflectedValue<'_>) {
    let Some(sync) = value.get::<String>() else {
        return;
    };
    let palette = theme::palette(ui);
    if sync == "in sync" {
        ui.label(RichText::new(sync).color(palette.added_color()));
    } else if sync.contains("ahead") || sync.contains('↑') {
        ui.label(RichText::new(sync).color(palette.accent_color()).strong());
    } else if sync == "no upstream" || sync == "no remote" {
        ui.label(RichText::new(sync).color(palette.warning_color()));
    } else {
        ui.label(RichText::new(sync).color(palette.muted_color()));
    }
}

fn show_selected_repo_actions(
    ui: &mut Ui,
    rows: &[TeamyGitRepoActivityRow],
    selected: &mut HashMap<Id, bool>,
    actions: &mut Vec<TeamyGitRepoActivityAction>,
) {
    let checked: Vec<&TeamyGitRepoActivityRow> = rows
        .iter()
        .filter(|row| selected.get(&TeamyGitRepoActivityRow::row_id(&row.path_text)) == Some(&true))
        .collect();
    if checked.is_empty() {
        return;
    }
    if checked.len() == 1
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
    {
        actions.push(TeamyGitRepoActivityAction::OpenRepo(PathBuf::from(
            &checked[0].path_text,
        )));
    }
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("{} selected", checked.len()));
        if checked.len() == 1 {
            let only = checked[0];
            if ui.small_button("Open Repo").clicked() {
                actions.push(TeamyGitRepoActivityAction::OpenRepo(PathBuf::from(
                    &only.path_text,
                )));
            }
            if ui.small_button("Copy Path").clicked() {
                actions.push(TeamyGitRepoActivityAction::CopyPaths(vec![
                    only.path_text.clone(),
                ]));
            }
            if ui.small_button("Reveal in Explorer").clicked() {
                actions.push(TeamyGitRepoActivityAction::RevealInExplorer(PathBuf::from(
                    &only.path_text,
                )));
            }
        } else if ui
            .small_button(format!("Copy Paths ({})", checked.len()))
            .clicked()
        {
            actions.push(TeamyGitRepoActivityAction::CopyPaths(
                checked.iter().map(|row| row.path_text.clone()).collect(),
            ));
        }
        if ui.small_button("Clear selection").clicked() {
            selected.clear();
        }
    });
    ui.add_space(4.0);
}

fn reveal_in_file_manager(path: &Path) -> eyre::Result<()> {
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(format!("/select,{}", path.display()))
            .spawn()?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg("-R").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = path.parent().unwrap_or(path);
        Command::new("xdg-open").arg(target).spawn()?;
        Ok(())
    }
}

impl ReviewGuiApp {
    /// Render the `Repos Activity` destination inside `PortalShell` using a virtualized
    /// `ReflectedTable` with non-blocking background refresh and quick filter controls.
    #[expect(
        clippy::too_many_lines,
        reason = "Coordinates Repos Activity toolbar, non-blocking loading state, virtualized ReflectedTable, and row actions on one surface"
    )]
    pub(super) fn show_repos_activity_view(&mut self, ui: &mut Ui) {
        self.repos_activity.poll();
        self.repos_activity.ensure_initial_load(ui.ctx());

        let mut actions: Vec<TeamyGitRepoActivityAction> = Vec::new();
        let mut trigger_refresh = false;
        let mut trigger_cancel = false;

        ui.horizontal_wrapped(|ui| {
            ui.label(theme::title("Repos Activity", 26.0));
            if let Some(report) = &self.repos_activity.report {
                let dirty_count = report
                    .repositories
                    .iter()
                    .filter(|repo| repo.dirty.is_dirty)
                    .count();
                let unpushed_count = report
                    .repositories
                    .iter()
                    .filter(|repo| repo.sync.is_unpushed())
                    .count();
                ui.add_space(6.0);
                ui.label(theme::secondary(format!(
                    "{} repos · {} dirty · {} unpushed",
                    report.repositories.len(),
                    dirty_count,
                    unpushed_count
                )));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.repos_activity.is_loading() {
                    if ui.button("Cancel").clicked() {
                        trigger_cancel = true;
                    }
                    ui.label(theme::secondary("Scanning…"));
                    ui.spinner();
                }
                if ui.button("Refresh").clicked() {
                    trigger_refresh = true;
                }
            });
        });
        ui.add_space(6.0);

        // Quick filter toolbar: timeframe selector + ShellCheckbox toggles.
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::secondary("Window:"));
            for timeframe in ReposActivityTimeframe::ALL {
                let selected = self.repos_activity.timeframe == timeframe;
                if ui.selectable_label(selected, timeframe.label()).clicked() && !selected {
                    self.repos_activity.timeframe = timeframe;
                    trigger_refresh = true;
                }
            }
            ui.separator();
            ui.add(ShellCheckbox::new(
                &mut self.repos_activity.dirty_only,
                "Dirty only",
            ));
            ui.add(ShellCheckbox::new(
                &mut self.repos_activity.unpushed_only,
                "Unpushed only",
            ));
        });
        ui.add_space(6.0);

        if trigger_cancel {
            self.repos_activity.cancel_refresh();
        } else if trigger_refresh {
            self.repos_activity.start_refresh(ui.ctx());
        }

        if let Some(error) = self.repos_activity.error.clone() {
            let warning = theme::palette(ui).warning_color();
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Dismiss").clicked() {
                    self.repos_activity.error = None;
                }
                ui.colored_label(warning, error);
            });
            ui.add_space(6.0);
        }

        if let Some(status) = self.repos_activity.status_message.clone() {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Dismiss").clicked() {
                    self.repos_activity.status_message = None;
                }
                ui.label(theme::secondary(status));
            });
            ui.add_space(6.0);
        }

        let Some(report) = &self.repos_activity.report else {
            Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .stroke(Stroke::new(
                    1.0,
                    ui.visuals().widgets.noninteractive.bg_stroke.color,
                ))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(16, 18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if self.repos_activity.is_loading() {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(theme::secondary(
                                "Discovering local Git repositories and checking recent activity…",
                            ));
                        });
                    } else {
                        ui.label(theme::secondary(
                            "No repository activity loaded yet. Select Refresh to scan local checkouts.",
                        ));
                    }
                });
            return;
        };

        let visible_entries = self.repos_activity.visible_entries();
        let rows: Vec<TeamyGitRepoActivityRow> = visible_entries
            .iter()
            .map(|entry| TeamyGitRepoActivityRow::from_entry(entry))
            .collect();

        show_selected_repo_actions(
            ui,
            &rows,
            &mut self.repos_activity.selected_rows,
            &mut actions,
        );

        let columns = [
            ReflectedTableColumn::<()>::new("Repository", "name")
                .with_width(250.0)
                .with_secondary_text("path_text")
                .with_identifier("path_text")
                .with_shell_icon(repo_icon)
                .with_row_link(),
            ReflectedTableColumn::new("Last Activity", "last_activity_at")
                .with_width(136.0)
                .with_presentation(ReflectedValuePresentation::RelativeTime),
            ReflectedTableColumn::new("Branch", "branch")
                .with_width(170.0)
                .groupable(),
            ReflectedTableColumn::new("Status", "status")
                .with_width(160.0)
                .groupable()
                .with_cell_renderer(render_status_cell),
            ReflectedTableColumn::new("Sync", "sync")
                .with_width(126.0)
                .groupable()
                .with_cell_renderer(render_sync_cell),
            ReflectedTableColumn::new("Recent Commits", "recent_commits").with_width(280.0),
            ReflectedTableColumn::new("Checkout", "checkout_kind")
                .with_width(124.0)
                .groupable()
                .hidden_by_default(),
            ReflectedTableColumn::new("Commits", "recent_commit_count")
                .with_width(84.0)
                .hidden_by_default(),
            ReflectedTableColumn::new("HEAD", "head_short_sha")
                .with_width(88.0)
                .hidden_by_default(),
            ReflectedTableColumn::new("Upstream", "upstream_branch")
                .with_width(140.0)
                .groupable()
                .hidden_by_default(),
            ReflectedTableColumn::new("Path", "path_text")
                .with_width(320.0)
                .hidden_by_default(),
        ];

        let mut details =
            TeamyGitRepoActivityRowDetails::new(&report.repositories, &self.launcher.form.sessions);
        let status_label = self
            .repos_activity
            .is_loading()
            .then_some("Refreshing repositories…");
        let _ = ReflectedTable::new("teamy-git-repos-activity", &columns)
            .with_result_count()
            .with_status(status_label)
            .with_search_hint("Search repositories, paths, branches, or commits")
            .initially_sorted_by("last_activity_at")
            .initially_descending()
            .show_explorable_with_details(
                ui,
                &rows,
                |row| TeamyGitRepoActivityRow::row_id(&row.path_text),
                &mut self.repos_activity.selected_rows,
                |row| {
                    actions.push(TeamyGitRepoActivityAction::OpenRepo(PathBuf::from(
                        &row.path_text,
                    )));
                },
                &mut details,
            );
        actions.extend(details.actions);

        for action in actions {
            self.apply_repo_activity_action(action);
        }
    }

    fn apply_repo_activity_action(&mut self, action: TeamyGitRepoActivityAction) {
        match action {
            TeamyGitRepoActivityAction::OpenRepo(path) => {
                self.launcher.form.mode = LauncherMode::Commits;
                self.launcher.form.repo_path = path.display().to_string();
                self.launcher.form.form_error = None;
                self.launcher.picker = None;
                self.tabs
                    .open_kept(TeamyGitRoute::CreateReview(LauncherMode::Commits));
                self.ctx.request_repaint();
            }
            TeamyGitRepoActivityAction::ResumeReview(session_id) => {
                self.tabs.open_kept(TeamyGitRoute::review(session_id));
                self.ctx.request_repaint();
            }
            TeamyGitRepoActivityAction::CopyPaths(paths) => {
                let count = paths.len();
                self.ctx.copy_text(paths.join("\n"));
                self.repos_activity.status_message = Some(if count == 1 {
                    "Copied repository path.".to_owned()
                } else {
                    format!("Copied {count} repository paths.")
                });
            }
            TeamyGitRepoActivityAction::RevealInExplorer(path) => {
                if let Err(error) = reveal_in_file_manager(&path) {
                    self.repos_activity.error = Some(format!(
                        "Failed to reveal {} in Explorer: {error}",
                        path.display()
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::SessionLauncherState;
    use crate::paths::AppHome;
    use crate::store::SessionStore;
    use crate::window_ipc::WindowDisplay;
    use crate::window_ipc::WindowIpcServer;
    use chrono::DateTime;
    use chrono::Utc;
    use cloud_terrastodon_ui_shell::portal_shell::PortalShell;
    use cloud_terrastodon_ui_shell::portal_shell_host::PortalShellHost;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::FullOutput;
    use eframe::egui::PointerButton;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::Shape;
    use eframe::egui::vec2;
    use gix::Id;
    use gix::ObjectId;
    use gix::Repository;
    use gix::ThreadSafeRepository;
    use gix::actor::SignatureRef;
    use gix::create;
    use gix::index::write;
    use gix::objs::tree::EntryKind;
    use gix::open;
    use gix::refs::transaction::PreviousValue;
    use std::fs;
    use std::fs::OpenOptions;
    use std::io::Write;
    use teamy_cancellation::CancellationToken;
    use teamy_git_review::operations::ReposActivityOperation;
    use teamy_git_review::operations::ReposActivityReport;
    use teamy_git_review::operations::ReposActivityRequest;
    use tempfile::TempDir;
    use tokio::runtime::Builder;
    use tokio::sync::mpsc;

    fn test_open_options() -> open::Options {
        open::Options::isolated().config_overrides([
            "init.defaultBranch=main",
            "core.autocrlf=false",
            "user.name=Fixture",
            "user.email=test@example.invalid",
        ])
    }

    fn init_repo(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        let _ = ThreadSafeRepository::init_opts(
            dir,
            create::Kind::WithWorktree,
            create::Options::default(),
            test_open_options(),
        )
        .unwrap();
    }

    #[expect(
        clippy::default_trait_access,
        reason = "gix does not re-export index::write::SharedPermissions on its stable API"
    )]
    fn write_index(repo: &Repository, tree: &ObjectId) {
        repo.index_from_tree(tree)
            .unwrap()
            .write(write::Options::default(), Default::default())
            .unwrap();
    }

    fn commit_file(
        dir: &Path,
        rel_path: &str,
        contents: &str,
        subject: &str,
        unix_secs: i64,
    ) -> ObjectId {
        fs::write(dir.join(rel_path), contents).unwrap();
        let repo: Repository = ThreadSafeRepository::open_opts(dir, test_open_options())
            .unwrap()
            .into();
        let mut editor = match repo.head_tree() {
            Ok(tree) => tree.edit().unwrap(),
            Err(_) => repo.empty_tree().edit().unwrap(),
        };
        let blob = repo.write_blob(contents.as_bytes()).unwrap();
        editor.upsert(rel_path, EntryKind::Blob, blob).unwrap();
        let tree = editor.write().unwrap().detach();
        write_index(&repo, &tree);
        let parents = repo.head().unwrap().id().map(Id::detach);
        let time_str = format!("{unix_secs} +0000");
        let sig = SignatureRef {
            name: "Fixture".into(),
            email: "test@example.invalid".into(),
            time: time_str.as_str(),
        };
        repo.commit_as(sig, sig, "HEAD", format!("{subject}\n"), tree, parents)
            .unwrap()
            .detach()
    }

    fn set_upstream(dir: &Path, branch: &str, remote: &str, target_oid: ObjectId) {
        let repo: Repository = ThreadSafeRepository::open_opts(dir, test_open_options())
            .unwrap()
            .into();
        repo.reference(
            format!("refs/remotes/{remote}/{branch}"),
            target_oid,
            PreviousValue::Any,
            "fixture upstream",
        )
        .unwrap();
        let mut config = OpenOptions::new()
            .append(true)
            .open(dir.join(".git/config"))
            .unwrap();
        writeln!(
            config,
            "\n[remote \"{remote}\"]\n\turl = https://example.invalid/org/repo.git\n\tfetch = +refs/heads/*:refs/remotes/{remote}/*\n[branch \"{branch}\"]\n\tremote = {remote}\n\tmerge = refs/heads/{branch}"
        )
        .unwrap();
    }

    fn texts(output: &FullOutput) -> Vec<String> {
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    fn text_center(output: &FullOutput, needle: &str) -> Option<Pos2> {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.text() == needle => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
    }

    fn text_y(output: &FullOutput, needle: &str) -> Option<f32> {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.text() == needle => {
                Some(text.visual_bounding_rect().top())
            }
            _ => None,
        })
    }

    fn run_frame(ctx: &Context, app: &mut ReviewGuiApp, events: Vec<Event>) -> FullOutput {
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
                focused: true,
                events,
                ..RawInput::default()
            },
            |ui| PortalShell::draw(app, ui),
        );
        out.textures_delta.clear();
        out
    }

    fn click_label(ctx: &Context, app: &mut ReviewGuiApp, label: &str) -> FullOutput {
        let frame = run_frame(ctx, app, vec![]);
        let pos = text_center(&frame, label)
            .unwrap_or_else(|| panic!("missing label {label:?} in {:?}", texts(&frame)));
        let _ = run_frame(
            ctx,
            app,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_frame(
            ctx,
            app,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        run_frame(ctx, app, vec![])
    }

    fn seed_activity_repos(now: DateTime<Utc>) -> (TempDir, ReposActivityReport) {
        let repos_dir = TempDir::new().unwrap();

        let synced_repo = repos_dir.path().join("alpha-synced");
        init_repo(&synced_repo);
        let synced_oid = commit_file(
            &synced_repo,
            "README.md",
            "ok\n",
            "Synced commit",
            now.timestamp() - 3_600,
        );
        set_upstream(&synced_repo, "main", "origin", synced_oid);

        let ahead_repo = repos_dir.path().join("beta-ahead");
        init_repo(&ahead_repo);
        let base_oid = commit_file(
            &ahead_repo,
            "main.rs",
            "v1\n",
            "Base",
            now.timestamp() - 7_200,
        );
        let _ = commit_file(
            &ahead_repo,
            "main.rs",
            "v2\n",
            "Ahead commit",
            now.timestamp() - 1_200,
        );
        set_upstream(&ahead_repo, "main", "origin", base_oid);

        let dirty_repo = repos_dir.path().join("gamma-dirty");
        init_repo(&dirty_repo);
        let _ = commit_file(
            &dirty_repo,
            "notes.txt",
            "old\n",
            "Old base",
            now.timestamp() - 10 * 86_400,
        );
        fs::write(dirty_repo.join("notes.txt"), "fresh dirty edit\n").unwrap();

        let report = CancellationToken::new()
            .with_scope(|cancel| {
                ReposActivityOperation::execute_at(
                    &ReposActivityRequest {
                        window: None,
                        roots: vec![repos_dir.path().to_path_buf()],
                        ..ReposActivityRequest::default()
                    },
                    now,
                    &cancel,
                )
            })
            .unwrap();
        (repos_dir, report)
    }

    #[test]
    fn repos_activity_view_renders_sorts_filters_and_opens_repo_on_activation() {
        let home_dir = TempDir::new().unwrap();
        let now = Utc::now();
        let (repos_dir, report) = seed_activity_repos(now);
        let expected_dirty_path = report
            .repositories
            .iter()
            .find(|repo| repo.name == "gamma-dirty")
            .unwrap()
            .path
            .display()
            .to_string();

        let store = SessionStore::new(AppHome(home_dir.path().to_path_buf()));
        let launcher = SessionLauncherState::load(&store);
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        let _guard = runtime.enter();
        let ctx = Context::default();
        theme::configure(&ctx);
        let (tx, ipc_rx) = mpsc::channel(8);
        let server = WindowIpcServer::start(
            store.app_home().clone(),
            tx,
            WindowIpcServer::egui_waker(ctx.clone()),
        )
        .unwrap();
        let mut app = ReviewGuiApp::new(store, launcher, None, None, server, ipc_rx, ctx.clone());
        app.display = WindowDisplay::Headless;
        app.repos_activity.explicit_roots = vec![repos_dir.path().to_path_buf()];
        app.repos_activity.report = Some(report);

        app.tabs_mut()
            .navigate_current(TeamyGitRoute::ReposActivity);
        app.sync_active_tab_session();

        let _ = run_frame(&ctx, &mut app, vec![]);
        let initial = run_frame(&ctx, &mut app, vec![]);
        let initial_texts = texts(&initial);
        for expected in [
            "Repos Activity",
            "Dirty only",
            "Unpushed only",
            "gamma-dirty",
            "beta-ahead",
            "alpha-synced",
            "↑1 ahead",
            "in sync",
            "1 unstaged",
        ] {
            assert!(
                initial_texts.iter().any(|t| t.contains(expected)),
                "Expected {expected:?} in Repos Activity view: {initial_texts:?}"
            );
        }
        let dirty_y = text_y(&initial, "gamma-dirty").expect("gamma-dirty row visible");
        let ahead_y = text_y(&initial, "beta-ahead").expect("beta-ahead row visible");
        let synced_y = text_y(&initial, "alpha-synced").expect("alpha-synced row visible");
        assert!(
            dirty_y < ahead_y && ahead_y < synced_y,
            "Expected newest-first ordering (dirty={dirty_y} < ahead={ahead_y} < synced={synced_y})"
        );

        let dirty_filtered = click_label(&ctx, &mut app, "Dirty only");
        let dirty_texts = texts(&dirty_filtered);
        assert!(app.repos_activity.dirty_only);
        assert!(dirty_texts.iter().any(|t| t == "gamma-dirty"));
        assert!(!dirty_texts.iter().any(|t| t == "beta-ahead"));
        assert!(!dirty_texts.iter().any(|t| t == "alpha-synced"));

        let _ = click_label(&ctx, &mut app, "Dirty only");
        let unpushed_filtered = click_label(&ctx, &mut app, "Unpushed only");
        let unpushed_texts = texts(&unpushed_filtered);
        assert!(!app.repos_activity.dirty_only);
        assert!(app.repos_activity.unpushed_only);
        assert!(unpushed_texts.iter().any(|t| t == "gamma-dirty"));
        assert!(unpushed_texts.iter().any(|t| t == "beta-ahead"));
        assert!(!unpushed_texts.iter().any(|t| t == "alpha-synced"));

        let _ = click_label(&ctx, &mut app, "gamma-dirty");
        assert_eq!(
            app.tabs().active(),
            &TeamyGitRoute::CreateReview(LauncherMode::Commits)
        );
        assert_eq!(app.launcher.form.mode, LauncherMode::Commits);
        assert_eq!(app.launcher.form.repo_path, expected_dirty_path);
    }
}
