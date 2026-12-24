use super::FolderBaseline;
use super::LauncherAction as Action;
use super::SessionLauncherState;
use super::theme;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker as Picker;
use eframe::egui::Label;
use eframe::egui::Margin;
use eframe::egui::TextEdit;
use eframe::egui::Ui;

#[derive(Clone)]
pub(super) struct RecentFolderDrag(pub String);

impl SessionLauncherState {
    fn choose_baseline(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::secondary("Compare against"));
            if ui
                .selectable_label(!self.has_git_base(), "Folder")
                .clicked()
                && self.has_git_base()
            {
                self.switch_baseline(FolderBaseline::Folder);
            }
            if ui
                .selectable_label(self.git_folder_base().is_some(), "Git revision")
                .on_hover_text("Read a local commit, branch or tag without checking it out")
                .clicked()
                && self.git_folder_base().is_none()
            {
                self.switch_baseline(FolderBaseline::Revision("HEAD".into()));
            }
            if ui
                .selectable_label(self.tag_prefixes().is_some(), "Release tags")
                .on_hover_text("Match local tags to generated folders by version")
                .clicked()
                && self.tag_prefixes().is_none()
            {
                self.switch_baseline(FolderBaseline::Tags {
                    tag: String::new(),
                    folder: String::new(),
                    selection: None,
                });
            }
        });
    }

    fn tag_fields(&mut self, ui: &mut Ui) -> bool {
        let FolderBaseline::Tags { tag, folder, .. } = &mut self.folder_baseline else {
            return false;
        };
        ui.horizontal_top(|ui| {
            let mut changed = false;
            let space = ui.available_width() - ui.spacing().item_spacing.x * 2.;
            let short = space * 0.245;
            for (label, input, hint, width, tip) in [
                ("Tag prefix", tag, "4.34.0-", short, "Required. Match local tags starting with this text."),
                ("Folder prefix", folder, "mc-", short, "Optional. Remove this text from the start of each folder name."),
                ("Git subdirectory", &mut self.folder_base_prefix, "Whole tree", space-short*2., "Optional. Compare this subtree in each tag, for example platform/minecraft/src."),
            ] {
                ui.vertical(|ui| {
                    ui.set_width(width);
                    let name = ui.label(theme::title(label, 15.));
                    changed |= ui.add_sized(
                        [width, 38.],
                        TextEdit::singleline(input).margin(Margin::symmetric(9, 9)).hint_text(hint)
                    ).labelled_by(name.id).on_hover_text(tip).changed();
                });
            }
            changed
        }).inner
    }

    fn folder_pin(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let FolderBaseline::Revision(revision) = &mut self.folder_baseline else {
            return;
        };
        let mut commit = |ui: &mut Ui| {
            Self::field(
                ui,
                "Revision",
                revision,
                "HEAD",
                Picker::BaseRevision,
                action,
            );
        };
        let mut prefix = |ui: &mut Ui| {
            let label = ui
                .horizontal(|ui| ui.label(theme::title("Subdirectory", 15.)))
                .inner;
            let edit = TextEdit::singleline(&mut self.folder_base_prefix)
                .margin(Margin::symmetric(11, 9))
                .hint_text("Whole tree");
            ui.add_sized([ui.available_width(), 38.], edit)
                .labelled_by(label.id)
                .on_hover_text(
                    "Optional path inside this revision, for example platform/minecraft/src",
                );
        };
        if ui.available_width() < 402. {
            commit(ui);
            prefix(ui);
        } else {
            ui.columns(2, |cols| {
                commit(&mut cols[0]);
                prefix(&mut cols[1]);
            });
        }
    }

    pub(super) fn folders(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        self.choose_baseline(ui);
        let git = self.has_git_base();
        let tags = self.tag_prefixes().is_some();
        let gap = if Self::short_form(ui) { 3. } else { 10. };
        ui.add_space(if git { 2. } else { gap });
        let base_changed = Self::field(
            ui,
            if git {
                "Base repository"
            } else {
                "Original folder"
            },
            &mut self.base_folder,
            if git {
                "Local repository root"
            } else {
                "Paste the original folder path"
            },
            Picker::BaseFolder,
            action,
        );
        ui.add_space(gap);
        if git && !tags {
            self.folder_pin(ui, action);
            ui.add_space(gap);
        }
        let head_changed = Self::field(
            ui,
            if tags {
                "Parent of version folders"
            } else {
                "Updated folder"
            },
            &mut self.head_folder,
            if tags {
                "Folder containing one directory per version"
            } else {
                "Paste the updated folder path"
            },
            Picker::HeadFolder,
            action,
        );
        if tags {
            ui.add_space(gap);
        }
        if (tags && self.tag_fields(ui)) || base_changed || head_changed {
            self.clear_pairs();
        }
        ui.add_space(2.);
        self.pair_summary(ui, tags);
        self.folder_note(ui, tags, git);
    }

    pub(super) fn pair_summary(&mut self, ui: &mut Ui, tags: bool) {
        let jars = self.mode == LauncherMode::Jars;
        let pairs = self.selected_pairs();
        if !pairs.is_empty() {
            let key = self.single_pair().map_or_else(
                || {
                    if jars && pairs.len() <= 3 {
                        return pairs.join(", ");
                    }
                    format!(
                        "{} {}",
                        pairs.len(),
                        if jars {
                            "JAR pairs"
                        } else if tags {
                            "release pairs"
                        } else {
                            "folder pairs"
                        }
                    )
                },
                str::to_owned,
            );
            let clear = ui
                .horizontal(|ui| {
                    ui.label(theme::secondary("Compare only"));
                    let width = (ui.available_width() - 96.).max(55.);
                    ui.add_sized(
                        [width, 28.],
                        Label::new(theme::title(key, 15.).color(theme::palette(ui).accent_color()))
                            .truncate(),
                    )
                    .on_hover_text(pairs.join("\n"));
                    ui.button("Clear")
                        .on_hover_text(if jars {
                            "Clear the version selection"
                        } else if tags {
                            "Choose a different set of release tags"
                        } else {
                            "Compare the two whole folders instead"
                        })
                        .clicked()
                })
                .inner;
            if clear {
                self.clear_pairs();
            }
        }
    }

    fn folder_note(&self, ui: &mut Ui, tags: bool, git: bool) {
        if tags && Self::short_form(ui) && !self.folder_pairs.is_empty() {
            return;
        }
        let example;
        let note: &str = if let Some((tag, folder)) = self.tag_prefixes()
            && self.folder_pairs.is_empty()
            && !tag.is_empty()
        {
            example = format!("Match tags like {tag}1.19.2 with folders like {folder}1.19.2.");
            &example
        } else if tags && self.folder_pairs.is_empty() {
            "Enter the start of a tag name, such as 4.34.0-. Folder prefixes are optional."
        } else if tags {
            "Each selected folder uses the commit shown in the tag picker."
        } else if git {
            "Uses committed files at the revision. The head includes ignored files and skips .git."
        } else if self.is_batch() {
            "Each pair gets a saved review. Matching snapshots keep your notes and progress."
        } else {
            "Compares files by relative path. Both folders stay unchanged. Includes ignored files and skips .git."
        };
        ui.label(theme::secondary(note).size(13.));
    }
}
