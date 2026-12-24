use super::PickerList;
use super::theme;
use crate::operations::MatchedFolder;
use crate::operations::ReviewPairsReport;
use eframe::egui::Align;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::Response;
use eframe::egui::ScrollArea;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::collections::BTreeSet;
use std::mem;
use std::path::Path;

#[derive(Clone, Debug)]
pub(super) struct FolderPairPicker {
    pub(super) report: ReviewPairsReport,
    selected: usize,
    pub(super) checked: BTreeSet<String>,
    focus: bool,
    tagged: bool,
}

impl FolderPairPicker {
    pub fn new(report: ReviewPairsReport) -> Self {
        Self {
            report,
            selected: 0,
            checked: BTreeSet::new(),
            focus: true,
            tagged: false,
        }
    }

    pub(super) fn with_tags(mut self, tagged: bool) -> Self {
        self.tagged = tagged;
        self
    }

    pub fn count(&self, query: &str) -> usize {
        self.report
            .pairs
            .iter()
            .filter(|p| p.matches(query))
            .count()
    }

    fn header(&self, ui: &mut Ui) {
        let roots = &self.report.roots;
        let name = |path: &str| {
            Path::new(path)
                .file_name()
                .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
        };
        let (title, tip) = if let Some(files) = &self.report.jars {
            (
                format!(
                    "{}   →   {}",
                    files.base.file_name(),
                    files.head.file_name()
                ),
                format!(
                    "{}/*/{}\n{}/*/{}",
                    roots.base, files.base, roots.head, files.head
                ),
            )
        } else {
            (
                format!("{}   →   {}", name(&roots.base), name(&roots.head)),
                format!("{}\n{}", roots.base, roots.head),
            )
        };
        ui.add(Label::new(theme::secondary(title)).truncate())
            .on_hover_text(tip);
        let before = self.report.base_only.len();
        let after = self.report.head_only.len();
        if before + after > 0 {
            ui.colored_label(
                theme::palette(ui).warning_color(),
                format!("{before} only in base    ·    {after} only in head"),
            )
            .on_hover_text(format!(
                "Base only\n{}\nHead only\n{}",
                self.report.base_only.join("\n"),
                self.report.head_only.join("\n")
            ));
        }
    }

    fn choose(ui: &mut Ui, pair: &MatchedFolder, confirm: bool, jars: bool) -> Option<String> {
        let preferred = pair.source.as_ref().unwrap_or(&pair.name);
        let label = if jars {
            "Use pair   →"
        } else if pair.source.is_some() {
            "Use src   →"
        } else {
            "Use folder   →"
        };
        ui.separator();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let select = theme::primary(ui, label, true)
                .on_hover_text(preferred)
                .clicked();
            let whole = pair.source.is_some()
                && ui
                    .add_sized([128., 40.], Button::new("Whole folder"))
                    .on_hover_text("Include ignored build outputs and other files outside src")
                    .clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(theme::title(&pair.name, 15.)).truncate())
                    .on_hover_text(&pair.name);
            });
            if whole {
                Some(pair.name.clone())
            } else if confirm || select {
                Some(preferred.clone())
            } else {
                None
            }
        })
        .inner
    }

    pub fn with_selection(mut self, keys: &[String]) -> Self {
        if let [key] = keys {
            self.selected = self
                .report
                .pairs
                .iter()
                .position(|p| p.name == *key || p.source.as_ref() == Some(key))
                .unwrap_or_default();
        } else {
            self.checked = keys
                .iter()
                .filter(|key| {
                    if self.report.jars.is_some() {
                        self.report.require_jar(key).is_ok()
                    } else {
                        self.report.resolve(key).is_ok()
                    }
                })
                .cloned()
                .collect();
        }
        self
    }

    fn selection_bar(
        ui: &mut Ui,
        matches: &[&MatchedFolder],
        checked: &mut BTreeSet<String>,
        jars: bool,
    ) {
        let sources = matches
            .iter()
            .filter_map(|pair| {
                if jars {
                    Some(&pair.name)
                } else {
                    pair.source.as_ref()
                }
            })
            .collect::<Vec<_>>();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !sources.is_empty(),
                    Button::new(if jars {
                        format!("Select {} pairs", sources.len())
                    } else {
                        format!("Select {} src", sources.len())
                    }),
                )
                .on_hover_text(if jars {
                    "Add every visible JAR pair to the selection."
                } else {
                    "Add every visible src pair. Skips rows without a listed source directory."
                })
                .clicked()
            {
                checked.extend(sources.into_iter().cloned());
            }
            if checked.is_empty() {
                ui.label(theme::secondary("↑ ↓ to choose   ·   Ctrl+Space to check").size(13.));
            } else {
                if ui.button("Clear checks").clicked() {
                    checked.clear();
                }
                ui.label(theme::secondary(format!("{} selected", checked.len())));
            }
        });
    }

    fn checkbox(ui: &mut Ui, checked: &mut BTreeSet<String>, key: &str, label: &str) {
        let mut picked = checked.contains(key);
        let tip = if label == "Select" {
            format!("Compare the two JARs for {key}")
        } else if label == "src" {
            format!("Compare {key} only")
        } else {
            format!("Compare everything under {key}, including ignored files")
        };
        if ui.checkbox(&mut picked, label).on_hover_text(tip).changed() {
            Self::toggle(checked, key);
        }
    }

    fn toggle(checked: &mut BTreeSet<String>, key: &str) {
        if !checked.remove(key) {
            checked.insert(key.to_owned());
        }
    }

    fn row(
        ui: &mut Ui,
        pair: &MatchedFolder,
        selected: bool,
        checked: &mut BTreeSet<String>,
        jars: bool,
    ) -> Response {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - if jars { 90. } else { 198. }).max(60.);
            let (label, tip) = if let Some(pin) = &pair.base_git {
                let tag = pin
                    .revision
                    .strip_prefix("refs/tags/")
                    .unwrap_or(&pin.revision);
                let prefix = pin
                    .prefix
                    .as_ref()
                    .map_or("Whole tree", |path| path.as_str());
                let label = if width < 350. {
                    format!("{tag} → {} · {:.8}", pair.name, pin.commit.as_str())
                } else {
                    format!("{tag}   →   {}   ·   {:.8}", pair.name, pin.commit.as_str())
                };
                (
                    label,
                    format!(
                        "{}\n{}\n{}   →   {}",
                        pin.revision, pin.commit, prefix, pair.name
                    ),
                )
            } else {
                (pair.name.clone(), pair.name.clone())
            };
            let button = Button::selectable(selected, (label, Atom::grow()))
                .min_size(vec2(width, Self::HEIGHT))
                .truncate();
            let clicked = ui
                .add_sized([width, Self::HEIGHT], button)
                .on_hover_text(tip);
            if jars {
                Self::checkbox(ui, checked, &pair.name, "Select");
                return clicked;
            }
            ui.allocate_ui_with_layout(
                vec2(58., Self::HEIGHT),
                Layout::left_to_right(Align::Center),
                |ui| {
                    if let Some(key) = &pair.source {
                        Self::checkbox(ui, checked, key, "src");
                    }
                },
            );
            Self::checkbox(ui, checked, &pair.name, "Whole folder");
            clicked
        })
        .inner
    }

    const HEIGHT: f32 = 34.;

    fn confirm_checks(
        ui: &mut Ui,
        checked: &BTreeSet<String>,
        confirm: bool,
    ) -> Option<Vec<String>> {
        ui.separator();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let select = theme::primary(ui, "Use selection   →", true).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let name = if checked.len() == 1 {
                    checked.first().cloned().unwrap_or_default()
                } else {
                    format!("{} pairs across all matches", checked.len())
                };
                ui.add(Label::new(theme::title(name, 15.)).truncate())
                    .on_hover_text(
                        checked
                            .iter()
                            .map(String::as_str)
                            .collect::<Vec<_>>()
                            .join("\n"),
                    );
            });
            (confirm || select).then(|| checked.iter().cloned().collect())
        })
        .inner
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Scroll offsets are in screen points"
    )]
    pub fn show(&mut self, ui: &mut Ui, query: &mut String) -> Option<Vec<String>> {
        self.header(ui);
        let jars = self.report.jars.is_some();
        let response = ui.add(
            PickerList::query_field(ui, query)
                .hint_text(if self.tagged {
                    "Find a tag, folder or commit"
                } else {
                    "Find a folder or version"
                })
                .desired_width(f32::INFINITY)
                .margin(8),
        );
        let focus = mem::take(&mut self.focus);
        if focus {
            response.request_focus();
        }
        let matches = self
            .report
            .pairs
            .iter()
            .filter(|pair| pair.matches(query))
            .collect::<Vec<_>>();
        Self::selection_bar(ui, &matches, &mut self.checked, jars);
        let count = matches.len();
        if count == 0 {
            ui.label(theme::secondary(if jars && self.report.pairs.is_empty() {
                "No matching builds. Check both filenames and the path below each * folder."
            } else if self.tagged && self.report.pairs.is_empty() {
                "No tags match these folders. Check both prefixes and the local tags."
            } else if self.report.pairs.is_empty() {
                "No shared subfolders. Go back to compare the two folders directly."
            } else {
                "No matching folders. Try a shorter name."
            }));
            return if self.checked.is_empty() {
                None
            } else {
                Self::confirm_checks(ui, &self.checked, false)
            };
        }
        let previous = self.selected;
        if response.changed() {
            self.selected = 0;
        }
        self.selected = self.selected.min(count - 1);
        let mut confirm = ui.is_enabled()
            && (response.has_focus()
                || response.lost_focus()
                || ui.memory(|mem| mem.focused().is_none()))
            && ui.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    self.selected = (self.selected + 1) % count;
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    self.selected = (self.selected + count - 1) % count;
                }
                if i.consume_key(Modifiers::COMMAND, Key::Space) {
                    let pair = matches[self.selected];
                    Self::toggle(
                        &mut self.checked,
                        pair.source.as_ref().unwrap_or(&pair.name),
                    );
                }
                i.consume_key(Modifiers::NONE, Key::Enter)
            });
        let mut scroll = ScrollArea::vertical()
            .id_salt("folder-pairs")
            .animated(false);
        let step = Self::HEIGHT + ui.spacing().item_spacing.y;
        let height = ((ui.available_height() - 76.) / step).floor().max(2.) * step
            - ui.spacing().item_spacing.y;
        if focus || previous != self.selected || response.changed() {
            scroll = scroll.vertical_scroll_offset(
                ((self.selected as f32 + 0.5) * step - height * 0.5).max(0.),
            );
        }
        scroll
            .max_height(height)
            .show_rows(ui, Self::HEIGHT, count, |ui, rows| {
                for index in rows {
                    let row = Self::row(
                        ui,
                        matches[index],
                        index == self.selected,
                        &mut self.checked,
                        jars,
                    );
                    if row.clicked() {
                        self.selected = index;
                        confirm = self.checked.is_empty() && row.double_clicked();
                    }
                }
            });
        if self.checked.is_empty() {
            Self::choose(ui, matches[self.selected], confirm, jars).map(|key| vec![key])
        } else {
            Self::confirm_checks(ui, &self.checked, confirm)
        }
    }
}

#[test]
fn enter_prefers_shared_source_even_after_scrolling_to_the_last_version() {
    use crate::domain::FolderPair;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut picker = FolderPairPicker::new(ReviewPairsReport {
        jars: None,
        roots: FolderPair {
            base_git: None,
            base: "before".into(),
            head: "after".into(),
        },
        pairs: (1..=50)
            .map(|n| MatchedFolder {
                base_git: None,
                name: format!("version-{n}"),
                source: Some(format!("version-{n}/src")),
            })
            .collect(),
        base_only: vec![],
        head_only: vec![],
    });
    let mut query = String::new();
    let mut chosen = None;
    for key in [None, None, Some(Key::ArrowUp), None, Some(Key::Enter)] {
        let events = key
            .map(|key| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            })
            .into_iter()
            .collect();
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |ui| {
                ui.set_max_size(vec2(410., 300.));
                if let Some(selection) = picker.show(ui, &mut query) {
                    chosen = Some(selection);
                }
            },
        )
        .textures_delta
        .clear();
    }
    assert_eq!(chosen, Some(vec!["version-50/src".to_owned()]));
}

#[test]
fn checking_with_the_keyboard_survives_a_version_filter() {
    check_then_filter(false, ["java-21/src", "java-8/src"]);
}

#[test]
fn checking_jar_builds_with_the_keyboard_survives_a_version_filter() {
    check_then_filter(true, ["java-21", "java-8"]);
}

#[cfg(test)]
fn check_then_filter(jars: bool, expected: [&str; 2]) {
    use crate::domain::FolderPair;
    use crate::domain::RepoRelativePath;
    use crate::operations::JarPaths;
    use eframe::egui::Context;
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut picker = FolderPairPicker::new(ReviewPairsReport {
        jars: jars.then(|| JarPaths {
            base: RepoRelativePath::parse("build/libs/base.jar").unwrap(),
            head: RepoRelativePath::parse("build/libs/head.jar").unwrap(),
        }),
        roots: FolderPair {
            base_git: None,
            base: "old".into(),
            head: "new".into(),
        },
        pairs: ["java-8", "java-17", "java-21"]
            .into_iter()
            .map(|name| MatchedFolder {
                base_git: None,
                name: name.into(),
                source: (!jars).then(|| format!("{name}/src")),
            })
            .collect(),
        base_only: vec![],
        head_only: vec![],
    });
    let mut query = String::new();
    let mut chosen = None;
    let key = |value, modifiers| Event::Key {
        key: value,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let ctrl = Modifiers::COMMAND | Modifiers::CTRL;
    for events in [
        vec![],
        vec![],
        vec![key(Key::Space, ctrl)],
        vec![Event::Text("21".into())],
        vec![key(Key::Space, ctrl)],
        vec![key(Key::Enter, Modifiers::NONE)],
    ] {
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |ui| {
                ui.set_max_size(vec2(430., 325.));
                if let Some(selection) = picker.show(ui, &mut query) {
                    chosen = Some(selection);
                }
            },
        )
        .textures_delta
        .clear();
    }
    assert_eq!(query, "21");
    assert_eq!(chosen.unwrap(), expected);
}
