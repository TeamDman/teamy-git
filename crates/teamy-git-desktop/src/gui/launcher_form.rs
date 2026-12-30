use super::FolderBaseline;
use super::LauncherAction as Action;
use super::ReviewIcon;
use super::SessionLauncherState;
use super::theme;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker as Picker;
use crate::operations::RepoBrowseOperation;
use crate::operations::ReviewPairsOperation;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Margin;
#[cfg(test)]
use eframe::egui::Modifiers;
use eframe::egui::RichText;
use eframe::egui::Stroke;
use eframe::egui::StrokeKind;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use std::mem;
use std::path::Path;
use teamy_git_review::hotkeys::ActionId;

impl SessionLauncherState {
    pub(super) fn setup(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let palette = theme::palette(ui);
        if ui.is_enabled() {
            self.drop_inputs(ui);
            if let Some(error) = &self.form_error {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(palette.warning_color(), error);
                });
                if ui.button("Dismiss").clicked() {
                    self.form_error = None;
                }
            }
        }
        let compact = Self::short_form(ui);
        if compact {
            ui.spacing_mut().item_spacing.y = 4.;
            ui.horizontal(|ui| {
                ui.label(theme::title("New review", 25.));
                if self.mode == LauncherMode::Github {
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.open_button(ui, action);
                    if ui.available_width() > 96. {
                        ui.label(theme::secondary(
                            super::keybinding::registry(ui.ctx()).shortcut(ActionId::Submit),
                        ));
                    }
                });
            });
            ui.add_space(6.);
        } else {
            ui.label(theme::title("New review", 32.));
            ui.label(
                RichText::new(if self.mode == LauncherMode::Jars {
                    "Inspect class files and resources without running either JAR."
                } else {
                    "Compare changes and leave private notes on the source."
                })
                .size(16.)
                .color(palette.muted_color()),
            );
            ui.add_space(18.);
        }
        let mut focus_github = false;
        let tab = (ui.available_width() - 3. * ui.spacing().item_spacing.x) / 4.;
        ui.horizontal(|ui| {
            for (mode, label, icon) in [
                (LauncherMode::Commits, "Commits", ReviewIcon::Branch),
                (LauncherMode::Folders, "Folders", ReviewIcon::Folder),
                (LauncherMode::Jars, "JARs", ReviewIcon::Archive),
                (LauncherMode::Github, "GitHub", ReviewIcon::Pull),
            ] {
                if icon.tab(ui, label, tab, self.mode == mode).clicked() {
                    self.mode = mode;
                    focus_github = mode == LauncherMode::Github;
                }
            }
        });
        ui.add_space(if compact { 8. } else { 20. });
        let commits = self.mode == LauncherMode::Commits;
        if self.mode == LauncherMode::Github {
            self.github(ui, action, focus_github);
        } else if self.mode == LauncherMode::Jars {
            self.jars(ui, action);
        } else if commits {
            self.commits(ui, action);
        } else {
            self.folders(ui, action);
        }
        ui.add_space(if compact { 3. } else { 8. });
        self.options(ui, commits, action);
        if self.mode == LauncherMode::Github {
            return;
        }
        if !compact {
            ui.add_space(12.);
            ui.separator();
            ui.add_space(12.);
            ui.horizontal(|ui| {
                self.open_button(ui, action);
                ui.add_space(4.);
                ui.label(theme::secondary(
                    super::keybinding::registry(ui.ctx()).shortcut(ActionId::Submit),
                ));
            });
        }
    }

    pub(super) fn short_form(ui: &Ui) -> bool {
        ui.ctx().viewport_rect().height() < 650.
    }

    fn open_button(&self, ui: &mut Ui, action: &mut Option<Action>) {
        let tip = if self.has_jar_patterns() {
            "Enter both JAR paths with one * folder each"
        } else if self.needs_match() {
            "Choose a repository and a head folder, then enter a tag prefix"
        } else if self.mode == LauncherMode::Commits {
            "Choose a repository and two revisions"
        } else if self.mode == LauncherMode::Jars {
            "Choose a base JAR and a head JAR"
        } else if self.git_folder_base().is_some() {
            "Choose a repository, revision and updated folder"
        } else {
            "Choose two source folders"
        };
        let action_name = if self.needs_match() {
            if self.mode == LauncherMode::Jars {
                "Match versions   →".into()
            } else {
                "Match tags   →".into()
            }
        } else if self.is_batch() {
            format!("Compare {} pairs   →", self.selected_pairs().len())
        } else if self.mode == LauncherMode::Jars {
            "Compare JARs   →".to_owned()
        } else if self.mode == LauncherMode::Folders && !self.has_git_base() {
            "Compare folders   →".to_owned()
        } else {
            "Open review   →".to_owned()
        };
        let primary = self.primary_action();
        if theme::primary(ui, &action_name, primary.is_some())
            .on_disabled_hover_text(tip)
            .clicked()
        {
            *action = primary;
        }
    }

    fn jars(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let examples = !self.jar_pairs.is_empty() && !self.has_jar_patterns();
        let base_edited = Self::field(
            ui,
            if examples { "Base example" } else { "Base JAR" },
            &mut self.base_jar,
            "Earlier build",
            Picker::BaseJar,
            action,
        );
        ui.add_space(if Self::short_form(ui) { 4. } else { 12. });
        let head_edited = Self::field(
            ui,
            if examples { "Head example" } else { "Head JAR" },
            &mut self.head_jar,
            "Updated build",
            Picker::HeadJar,
            action,
        );
        if base_edited || head_edited {
            self.jar_pairs.clear();
        }
        ui.add_space(2.);
        self.pair_summary(ui, false);
        if !self.jar_pairs.is_empty() && Self::short_form(ui) {
            return;
        }
        let hint = if examples {
            "Compare these filenames in each selected version folder."
        } else if self.has_jar_patterns() {
            "Each * matches one folder name. Only the two named files are read."
        } else if self.can_match() {
            "Compare these builds or match the same filenames across version folders."
        } else if Self::short_form(ui) {
            "Drop two JARs here. Neither archive will run."
        } else {
            "Drop two JARs or browse for each build. Use a * folder in both paths to compare versions."
        };
        ui.label(theme::secondary(hint));
    }

    fn commits(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        Self::field(
            ui,
            "Repository",
            &mut self.repo_path,
            "Paste or drop a repository folder",
            Picker::Repository,
            action,
        );
        ui.add_space(12.);
        let base = |ui: &mut Ui, value: &mut String, action: &mut Option<Action>| {
            Self::field(ui, "Base", value, "main", Picker::BaseRevision, action);
        };
        let head = |ui: &mut Ui, value: &mut String, action: &mut Option<Action>| {
            Self::field(ui, "Head", value, "HEAD", Picker::HeadRevision, action);
        };
        if ui.available_width() < 470. {
            base(ui, &mut self.base, action);
            head(ui, &mut self.head, action);
        } else {
            ui.columns(2, |cols| {
                base(&mut cols[0], &mut self.base, action);
                head(&mut cols[1], &mut self.head, action);
            });
        }
        ui.add_space(2.);
        let left = self.revision_hint(ui, "Base", &self.base);
        let right = self.revision_hint(ui, "Head", &self.head);
        if !left && !right {
            ui.label(theme::secondary(
                "Choose a branch, tag or commit. The review stays pinned when a branch moves.",
            ));
        }
    }

    fn revision_hint(&self, ui: &mut Ui, side: &str, value: &str) -> bool {
        let (kind, detail, tip) = if let Some(commit) = self.picked_commit(value) {
            (
                &commit.id.as_str()[..8],
                commit.subject.as_str(),
                format!("{}\n{}\n{}", commit.subject, commit.author, commit.id),
            )
        } else if let Some(name) = value.strip_prefix("refs/heads/") {
            ("Branch", name, value.to_owned())
        } else if let Some(name) = value.strip_prefix("refs/remotes/") {
            ("Remote", name, value.to_owned())
        } else if let Some(name) = value.strip_prefix("refs/tags/") {
            ("Tag", name, value.to_owned())
        } else {
            return false;
        };
        let palette = theme::palette(ui);
        ui.horizontal(|ui| {
            ui.label(theme::secondary(side));
            ui.label(theme::secondary(kind).color(palette.accent_color()));
            ui.add(Label::new(theme::secondary(detail).color(palette.text_color())).truncate())
                .on_hover_text(tip);
        });
        true
    }

    fn needs_match(&self) -> bool {
        (self.tag_prefixes().is_some() || self.has_jar_patterns())
            && self.selected_pairs().is_empty()
    }

    pub(super) fn primary_action(&self) -> Option<Action> {
        if self.mode == LauncherMode::Github {
            return self.github_primary();
        }
        if self.needs_match() {
            self.can_match().then_some(Action::Pick(Picker::Pairs))
        } else {
            self.ready().then_some(Action::Open)
        }
    }

    pub(super) fn path_buttons(ui: &mut Ui, target: Picker, action: &mut Option<Action>) {
        #[cfg(windows)]
        {
            if theme::action(ui, "Browse…")
                .on_hover_text("Choose with the Windows file dialog")
                .clicked()
            {
                *action = Some(Action::Browse(target));
            }
        }
        let caption = if cfg!(windows) { "In app" } else { "Browse" };
        if theme::action(ui, caption)
            .on_hover_text("Browse drives and filter names inside Teamy Git")
            .clicked()
        {
            *action = Some(Action::Pick(target));
        }
    }

    pub(super) fn field(
        ui: &mut Ui,
        label: &str,
        value: &mut String,
        hint: &'static str,
        target: Picker,
        action: &mut Option<Action>,
    ) -> bool {
        let palette = theme::palette(ui);
        let revision = matches!(target, Picker::BaseRevision | Picker::HeadRevision);
        let name = ui
            .horizontal(|ui| {
                let name = ui.label(theme::title(label, 15.));
                let path = Path::new(value.trim());
                if matches!(target, Picker::BaseJar | Picker::HeadJar)
                    && let Some(version) = ReviewPairsOperation::jar_version(path)
                    && let Some(file) = path.file_name().and_then(|f| f.to_str())
                {
                    let caption = theme::secondary(format!("{version}   ·   {file}"))
                        .color(palette.accent_color());
                    ui.add(Label::new(caption).truncate())
                        .on_hover_text(value.as_str());
                } else if !revision && !value.is_empty() {
                    theme::path_tail(ui, value, 3);
                }
                name
            })
            .inner;
        ui.horizontal(|ui| {
            let count = if cfg!(windows) && !revision { 2. } else { 1. };
            let width =
                (ui.available_width() - count * (82. + ui.spacing().item_spacing.x)).max(50.);
            let edit = TextEdit::singleline(value)
                .margin(Margin::symmetric(11, 9))
                .hint_text(hint);
            let response = ui.add_sized([width, 38.], edit).labelled_by(name.id);
            let mut changed = response.changed();
            if matches!(target, Picker::BaseFolder | Picker::HeadFolder) {
                use super::launcher_folders::RecentFolderDrag;
                if response.dnd_hover_payload::<RecentFolderDrag>().is_some() {
                    ui.painter().rect_stroke(
                        response.rect,
                        4.,
                        Stroke::new(2., palette.accent_color()),
                        StrokeKind::Outside,
                    );
                }
                if let Some(folder) = response.dnd_release_payload::<RecentFolderDrag>() {
                    value.clone_from(&folder.0);
                    changed = true;
                }
            }
            // Wait until a drive letter is submitted. Expanding the colon as
            // it is typed inserts a second slash and moves the caret.
            if !revision
                && (changed && value.trim().ends_with('"')
                    || value.trim().ends_with(':')
                        && (response.lost_focus()
                            || response.has_focus() && ui.input(|i| i.key_pressed(Key::Enter))))
            {
                *value = RepoBrowseOperation::input_path(value);
            }
            if !value.is_empty() {
                response.on_hover_text(value.as_str());
            }
            if revision {
                if theme::action(ui, "Choose").clicked() {
                    *action = Some(Action::Pick(target));
                }
            } else {
                Self::path_buttons(ui, target, action);
            }
            changed
        })
        .inner
    }

    fn sides(&mut self) -> Option<(&mut String, &mut String)> {
        match self.mode {
            LauncherMode::Commits => Some((&mut self.base, &mut self.head)),
            LauncherMode::Folders => Some((&mut self.base_folder, &mut self.head_folder)),
            LauncherMode::Jars => Some((&mut self.base_jar, &mut self.head_jar)),
            LauncherMode::Github => None,
        }
    }

    pub(super) fn fill_sides(
        &mut self,
        left: Option<String>,
        right: Option<String>,
    ) -> eyre::Result<()> {
        let paths = matches!(self.mode, LauncherMode::Folders | LauncherMode::Jars);
        let normalize = |value: String| {
            if paths {
                RepoBrowseOperation::input_path(&value)
            } else {
                value
            }
        };
        let Some((base, head)) = self.sides() else {
            eyre::ensure!(
                left.is_none() && right.is_none(),
                "GitHub reviews only need --url"
            );
            return Ok(());
        };
        if let Some(value) = left {
            *base = normalize(value);
        }
        if let Some(value) = right {
            *head = normalize(value);
        }
        Ok(())
    }

    pub(super) fn swap_sides(&mut self) -> eyre::Result<()> {
        eyre::ensure!(
            !self.has_git_base(),
            "Return to two folders before swapping sides."
        );
        let (base, head) = self
            .sides()
            .ok_or_else(|| eyre::eyre!("A GitHub pull request fixes both sides."))?;
        mem::swap(base, head);
        Ok(())
    }

    fn options(&mut self, ui: &mut Ui, commits: bool, action: &mut Option<Action>) {
        ui.horizontal_wrapped(|ui| {
            if !self.is_batch() {
                let label = if self.advanced {
                    "−  More options"
                } else {
                    "+  More options"
                };
                if ui
                    .add(Button::new(theme::secondary(label)).frame_when_inactive(false))
                    .clicked()
                {
                    self.advanced = !self.advanced;
                }
            }
            if self.mode == LauncherMode::Jars
                && self.can_match()
                && !self.needs_match()
                && ui
                    .button(if self.jar_pairs.is_empty() {
                        "Match versions"
                    } else {
                        "Edit selection"
                    })
                    .on_hover_text("Find these exact builds in matching sibling folders")
                    .clicked()
            {
                *action = Some(Action::Pick(Picker::Pairs));
            }
            if self.mode == LauncherMode::Folders
                && self.git_folder_base().is_none()
                && !self.needs_match()
                && ui
                    .add_enabled(
                        self.can_match(),
                        Button::new(if self.is_batch() || self.tag_prefixes().is_some() {
                            "Edit selection"
                        } else {
                            "Match subfolders"
                        }),
                    )
                    .on_hover_text("Choose folder pairs or their src directories")
                    .on_disabled_hover_text("Choose both folders first")
                    .clicked()
            {
                *action = Some(Action::Pick(Picker::Pairs));
            }
            if self.mode != LauncherMode::Github
                && !self.has_git_base()
                && ui
                    .add(Button::new(theme::secondary("Swap sides")).frame_when_inactive(false))
                    .clicked()
                && let Err(error) = self.swap_sides()
            {
                self.form_error = Some(error.to_string());
            }
        });
        if self.advanced && !self.is_batch() {
            let count = if commits { 3 } else { 1 };
            ui.columns(count, |cols| {
                let input = |ui: &mut Ui, name: &str, value: &mut String, hint: &'static str| {
                    let label = ui.label(theme::secondary(name));
                    ui.add(
                        TextEdit::singleline(value)
                            .margin(7)
                            .hint_text(hint)
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label.id);
                };
                input(
                    &mut cols[0],
                    "Session ID",
                    &mut self.session_id,
                    "Automatic",
                );
                if commits {
                    input(
                        &mut cols[1],
                        "Merge base",
                        &mut self.merge_base,
                        "Automatic",
                    );
                    input(&mut cols[2], "PR number", &mut self.pr_number, "Optional");
                }
            });
        }
    }

    fn drop_inputs(&mut self, ui: &Ui) {
        ui.input(|input| {
            let files = &input.raw.dropped_files;
            if files.is_empty() {
                return;
            }
            if files.len() > 2 {
                self.form_error = Some("Drop one path or a pair to compare.".into());
                return;
            }
            self.accept_drop(
                files[0].path().display().to_string(),
                files.get(1).map(|f| f.path().display().to_string()),
            );
        });
    }

    fn accept_drop(&mut self, first: String, second: Option<String>) {
        self.form_error = None;
        let jar =
            |path: &str| RepoBrowseOperation::is_jar(Path::new(path)) && !Path::new(path).is_dir();
        if second
            .as_deref()
            .is_some_and(|path| jar(path) != jar(&first))
        {
            self.form_error = Some("Drop two JAR files or two folders of the same kind.".into());
            return;
        }
        if jar(&first) {
            self.mode = LauncherMode::Jars;
            self.jar_pairs.clear();
            if let Some(second) = second {
                self.base_jar = first;
                self.head_jar = second;
            } else if self.base_jar.is_empty() {
                self.base_jar = first;
            } else {
                self.head_jar = first;
            }
        } else if let Some(second) = second {
            self.mode = LauncherMode::Folders;
            self.switch_baseline(FolderBaseline::Folder);
            self.base_folder = first;
            self.head_folder = second;
        } else if self.mode != LauncherMode::Folders {
            self.mode = LauncherMode::Commits;
            self.repo_path = first;
        } else {
            self.clear_pairs();
            if self.base_folder.is_empty() {
                self.base_folder = first;
            } else {
                self.head_folder = first;
            }
        }
    }
}

#[test]
fn jar_drops_use_a_separate_pair_and_keep_other_comparisons_intact() {
    let mut form = SessionLauncherState {
        base_folder: "old".into(),
        head_folder: "new".into(),
        ..SessionLauncherState::default()
    };
    form.accept_drop("a.jar".into(), None);
    assert_eq!(form.mode, LauncherMode::Jars);
    assert!(!form.ready());
    form.accept_drop("b.JAR".into(), None);
    assert!(form.ready());
    form.accept_drop("old".into(), Some("c.jar".into()));
    assert!(form.form_error.is_some());
    assert_eq!(form.head_jar, "b.JAR");
    form.accept_drop("base.jar".into(), Some("head.jar".into()));
    assert!(form.form_error.is_none());
    assert_eq!(form.base_jar, "base.jar");
    assert_eq!(form.head_jar, "head.jar");
    assert_eq!(form.base_folder, "old");
    assert_eq!(form.head_folder, "new");
}

#[test]
fn recent_folder_drag_targets_only_the_requested_slot() {
    use super::launcher_folders::RecentFolderDrag;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::PointerButton;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::Rect;
    use eframe::egui::vec2;
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut original = "old".to_owned();
    let mut updated = "new".to_owned();
    let mut frame = |events: Vec<Event>, path: &str| {
        let mut points = [Pos2::ZERO; 3];
        ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(850., 500.))),
                events,
                ..RawInput::default()
            },
            |ui| {
                let drag = ui.dnd_drag_source(
                    ui.id().with("test-folder"),
                    RecentFolderDrag(path.to_owned()),
                    |ui| ui.label("Recent folder"),
                );
                points[0] = drag.response.rect.center();
                let mut action = None;
                let base = ui.scope(|ui| {
                    SessionLauncherState::field(
                        ui,
                        "Original folder",
                        &mut original,
                        "",
                        Picker::BaseFolder,
                        &mut action,
                    )
                });
                points[1] = Pos2::new(
                    base.response.rect.left() + 40.,
                    base.response.rect.bottom() - 19.,
                );
                let head = ui.scope(|ui| {
                    SessionLauncherState::field(
                        ui,
                        "Updated folder",
                        &mut updated,
                        "",
                        Picker::HeadFolder,
                        &mut action,
                    )
                });
                points[2] = Pos2::new(
                    head.response.rect.left() + 40.,
                    head.response.rect.bottom() - 19.,
                );
                assert!(action.is_none());
            },
        )
        .textures_delta
        .clear();
        (points, original.clone(), updated.clone())
    };
    let pointer = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for (index, path) in [(1, "first"), (2, "second")] {
        let (points, _, _) = frame(vec![], path);
        frame(
            vec![Event::PointerMoved(points[0]), pointer(points[0], true)],
            path,
        );
        frame(vec![Event::PointerMoved(points[index])], path);
        frame(vec![Event::PointerMoved(points[index])], path);
        let (_, base, head) = frame(vec![pointer(points[index], false)], path);
        assert_eq!(base, "first");
        assert_eq!(head, if index == 1 { "new" } else { "second" });
    }
}
