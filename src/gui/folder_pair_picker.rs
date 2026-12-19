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
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::vec2;
use std::mem;
use std::path::Path;

#[derive(Clone, Debug)]
pub(super) struct FolderPairPicker {
    report: ReviewPairsReport,
    selected: usize,
    focus: bool,
}

impl FolderPairPicker {
    pub fn new(report: ReviewPairsReport) -> Self {
        Self {
            report,
            selected: 0,
            focus: true,
        }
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
        let title = format!("{}   →   {}", name(&roots.base), name(&roots.head));
        ui.add(Label::new(theme::secondary(title)).truncate())
            .on_hover_text(format!("{}\n{}", roots.base, roots.head));
        let before = self.report.base_only.len();
        let after = self.report.head_only.len();
        if before + after > 0 {
            ui.colored_label(
                theme::WARNING,
                format!("{before} only in base    ·    {after} only in head"),
            )
            .on_hover_text(format!(
                "Base only\n{}\nHead only\n{}",
                self.report.base_only.join("\n"),
                self.report.head_only.join("\n")
            ));
        }
    }

    fn choose(ui: &mut Ui, pair: &MatchedFolder, confirm: bool) -> Option<String> {
        let preferred = pair.source.as_ref().unwrap_or(&pair.name);
        let label = if pair.source.is_some() {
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

    #[expect(
        clippy::cast_precision_loss,
        reason = "Scroll offsets are in screen points"
    )]
    pub fn show(&mut self, ui: &mut Ui, query: &mut String) -> Option<String> {
        self.header(ui);
        let response = ui.add(
            TextEdit::singleline(query)
                .hint_text("Find a folder or version")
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
        let count = matches.len();
        if count == 0 {
            ui.label(theme::secondary(if self.report.pairs.is_empty() {
                "No shared subfolders. Go back to compare the two folders directly."
            } else {
                "No matching folders. Try a shorter name."
            }));
            return None;
        }
        let previous = self.selected;
        if response.changed() {
            self.selected = 0;
        }
        let enter = (response.has_focus()
            || response.lost_focus()
            || ui.memory(|mem| mem.focused().is_none()))
            && ui.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    self.selected = (self.selected + 1) % count;
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    self.selected = (self.selected + count - 1) % count;
                }
                i.consume_key(Modifiers::NONE, Key::Enter)
            });
        self.selected = self.selected.min(count - 1);
        let sources = matches.iter().filter(|p| p.source.is_some()).count();
        ui.label(
            theme::secondary(format!(
                "{count} shared   ·   {sources} with src    ·    ↑ ↓ to choose, Enter to select"
            ))
            .size(13.),
        );
        let mut scroll = ScrollArea::vertical()
            .id_salt("folder-pairs")
            .animated(false);
        let row_height = 34.;
        let step = row_height + ui.spacing().item_spacing.y;
        let height = ((ui.available_height() - 76.) / step).floor().max(2.) * step
            - ui.spacing().item_spacing.y;
        if focus || previous != self.selected || response.changed() {
            scroll = scroll.vertical_scroll_offset(
                ((self.selected as f32 + 0.5) * step - height * 0.5).max(0.),
            );
        }
        let mut confirm = enter;
        scroll
            .max_height(height)
            .show_rows(ui, row_height, count, |ui, rows| {
                for index in rows {
                    let pair = matches[index];
                    let label = if pair.source.is_some() {
                        "src"
                    } else {
                        "Whole folder"
                    };
                    let button = Button::selectable(
                        index == self.selected,
                        (
                            pair.name.as_str(),
                            Atom::grow(),
                            theme::secondary(label).monospace().size(13.),
                        ),
                    )
                    .min_size(vec2(ui.available_width(), row_height))
                    .truncate();
                    let row = ui.add(button).on_hover_text(&pair.name);
                    if row.clicked() {
                        self.selected = index;
                        confirm = row.double_clicked();
                    }
                }
            });
        Self::choose(ui, matches[self.selected], confirm)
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
        roots: FolderPair {
            base: "before".into(),
            head: "after".into(),
        },
        pairs: (1..=50)
            .map(|n| MatchedFolder {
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
    assert_eq!(chosen.as_deref(), Some("version-50/src"));
}
