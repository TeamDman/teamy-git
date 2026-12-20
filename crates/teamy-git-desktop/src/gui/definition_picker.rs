use super::PickerList;
use super::PickerRow;
use super::theme;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::operations::DefinitionMatch;
use crate::operations::FilesDefinitionsOperation;
use crate::operations::FilesDefinitionsReport;
use crate::window_ipc::DefinitionAction as Action;
use crate::window_ipc::DefinitionPickerSnapshot;
use eframe::egui::Align;
use eframe::egui::Button;
use eframe::egui::Context;
use eframe::egui::Frame;
use eframe::egui::Key;
use eframe::egui::Label;
use eframe::egui::Layout;
use eframe::egui::Modifiers;
use eframe::egui::Ui;
use eframe::egui::vec2;

#[derive(Debug, Default)]
pub(super) struct DefinitionPicker {
    query: String,
    pub result: Option<FilesDefinitionsReport>,
    list: PickerList,
    focus: bool,
    pub error: Option<String>,
}

impl DefinitionPicker {
    pub fn prompt() -> Self {
        Self {
            focus: true,
            ..Self::default()
        }
    }

    pub fn found(report: FilesDefinitionsReport) -> Self {
        Self {
            list: PickerList::at(
                report
                    .recommendation
                    .as_ref()
                    .and_then(|rank| rank.decision.suggested_number)
                    .map_or(0, |n| n.saturating_sub(1)),
            ),
            query: report.symbol.clone().unwrap_or_default(),
            result: Some(report),
            ..Self::default()
        }
    }

    pub fn snapshot(&self) -> DefinitionPickerSnapshot {
        let result = self.result.as_ref();
        let match_count = result.map_or(0, |r| r.definitions.len());
        DefinitionPickerSnapshot {
            symbol: result.and_then(|r| r.symbol.clone()),
            path: result.and_then(|r| r.path.clone()),
            files_searched: result.map_or(0, |r| r.files_searched),
            match_count,
            suggested_number: result
                .and_then(|r| r.recommendation.as_ref())
                .and_then(|rank| rank.decision.suggested_number),
            ranked: result.is_some_and(|r| r.recommendation.is_some()),
            selected_number: (self.list.selected < match_count).then_some(self.list.selected + 1),
        }
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        revision: Revision,
        site: Option<(&RepoRelativePath, usize)>,
    ) -> Option<Action> {
        let modal = theme::modal("definition-search")
            .frame(Frame::window(&ctx.global_style()).inner_margin(20.).fill(theme::CANVAS))
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 108.).min(676.));
                ui.horizontal(|ui| {
                    ui.label(theme::title("Go to definition", 21.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(Button::new("Close   Esc").frame_when_inactive(false)).clicked() {
                            ui.close();
                        }
                    });
                });
                ui.add_space(5.);
                let mut action = self.input(ui);
                if let Some(error) = &self.error {
                    ui.colored_label(theme::WARNING, error);
                }
                if let Some(result) = &self.result {
                    let count = result.definitions.len();
                    if let Some(request) = Self::summary(ui, result, site) {
                        action = Some(request);
                    }
                    if count == 0 {
                        ui.label("No declarations found in these head files. The definition may be unchanged or in a dependency.");
                    } else if let Some(number) = self.results(ui) {
                        action = Some(Action::Pick { number, expected_view_revision: revision });
                    }
                } else {
                    ui.label(theme::secondary("Enter an exact name to search changed Java, Rust, JavaScript and TypeScript files."));
                }
                action
            });
        if modal.should_close() {
            Some(Action::Dismiss)
        } else {
            modal.inner
        }
    }

    fn summary(
        ui: &mut Ui,
        result: &FilesDefinitionsReport,
        site: Option<(&RepoRelativePath, usize)>,
    ) -> Option<Action> {
        let mut action = None;
        let count = result.definitions.len();
        let scope = result.path.as_ref().map_or_else(
            || format!("{} changed source files", result.files_searched),
            |p| p.as_str().to_owned(),
        );
        ui.horizontal(|ui| {
            if count > 1 && result.symbol.is_some() {
                if let Some(advice) = &result.recommendation {
                    let label = advice.decision.suggested_number.map_or_else(|| "No agreement".to_owned(), |n| format!("Julia suggests #{n}"));
                    ui.label(theme::secondary(label).color(theme::ACCENT))
                        .on_hover_text(format!("Local suggestion for {} line {}. Check the declaration before using it.", advice.from, advice.line));
                } else {
                    let reason = FilesDefinitionsOperation::can_rank(result).err().map(|e| e.to_string())
                        .or_else(|| site.is_none().then(|| "Select a head line containing the name, then search again.".to_owned()));
                    let response = ui.add_enabled(reason.is_none(), Button::new("Suggest locally"));
                    if response.clicked() {
                        action = Some(Action::Rank);
                    }
                    if let Some(hint) = reason {
                        response.on_disabled_hover_text(hint);
                    } else if let Some((path, line)) = site {
                        response.on_hover_text(format!("Ask teamy-llm to compare the declaration labels with {} line {line} and up to six previous lines. Runs locally on the CPU.", path.file_name()));
                    }
                }
                ui.separator();
            }
            let plural = if count == 1 { "match" } else { "matches" };
            ui.add(Label::new(theme::secondary(format!("{count} {plural}   ·   {scope}"))).truncate()).on_hover_text(scope);
        });
        action
    }

    fn input(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        ui.horizontal(|ui| {
            let output = ui.add(
                PickerList::query_field(ui, &mut self.query)
                    .hint_text("Symbol name")
                    .margin(8)
                    .desired_width((ui.available_width() - 208.).max(120.)),
            );
            if self.focus {
                output.request_focus();
                self.focus = false;
            }
            if output.changed() {
                self.result = None;
                self.error = None;
            }
            let submit = ui
                .add_enabled(
                    !self.query.trim().is_empty(),
                    Button::new("Search").min_size(vec2(76., 34.)),
                )
                .clicked();
            if submit
                || (self.result.is_none()
                    && !self.query.trim().is_empty()
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)))
            {
                action = Some(Action::Search {
                    symbol: self.query.trim().into(),
                    jump_if_unique: None,
                });
            }
            if ui
                .add(Button::new("File outline").min_size(vec2(104., 34.)))
                .on_hover_text("List declarations in the selected file   Ctrl+Shift+O")
                .clicked()
            {
                action = Some(Action::Outline);
            }
        });
        action
    }

    fn results(&mut self, ui: &mut Ui) -> Option<usize> {
        let hits = &self.result.as_ref()?.definitions;
        self.list
            .show(
                ui,
                hits.len(),
                ui.ctx().viewport_rect().height() - 230.,
                true,
                |ui, i, selected| Self::row(ui, &hits[i], i + 1, selected),
            )
            .map(|i| i + 1)
    }

    fn row(ui: &mut Ui, hit: &DefinitionMatch, number: usize, selected: bool) -> bool {
        let decl = &hit.declaration;
        let title = decl.qualified_name();
        PickerRow {
            number,
            kind: decl.kind.label(),
            title: &title,
            detail: hit.path.as_str(),
            location: &format!("Line {}", decl.line),
            tip: &format!("{}\n{}:{}:{}", title, hit.path, decl.line, decl.column),
        }
        .show(ui, selected)
    }
}

#[test]
fn typing_a_symbol_and_pressing_enter_submits_once() {
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    let ctx = Context::default();
    theme::configure(&ctx);
    let revision = Revision::INITIAL;
    let mut picker = DefinitionPicker::prompt();
    let mut actions = Vec::new();
    for events in [
        vec![],
        vec![],
        vec![Event::Text("load".to_owned())],
        vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        vec![],
    ] {
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |_| {
                if let Some(action) = picker.show(&ctx, revision, None) {
                    actions.push(action);
                }
            },
        )
        .textures_delta
        .clear();
    }
    assert_eq!(
        actions,
        [Action::Search {
            symbol: "load".into(),
            jump_if_unique: None
        }]
    );
}

#[test]
fn declaration_cards_have_a_fixed_height_and_arrows_wrap_to_the_last_row() {
    use crate::domain::BlobId;
    use crate::domain::ComparisonIdentity;
    use crate::domain::DefinitionScope;
    use crate::domain::GitObjectId;
    use crate::domain::RepoRelativePath;
    use crate::domain::SessionId;
    use crate::domain::StateProvenance;
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    use teamy_git_symbols::Declaration;
    use teamy_git_symbols::DeclarationKind;
    let ctx = Context::default();
    theme::configure(&ctx);
    let id = GitObjectId::parse("a".repeat(40)).unwrap();
    let hit = DefinitionMatch {
        unchanged: false,
        template: false,
        path: RepoRelativePath::parse(format!("{}.java", "long/path/".repeat(15))).unwrap(),
        blob_id: BlobId::parse(id.as_str()).unwrap(),
        declaration: Declaration {
            name: "execute".into(),
            kind: DeclarationKind::Method,
            container: Some("LongClass".repeat(20)),
            line: 37,
            column: 1,
            byte_start: 50,
            byte_end: 57,
        },
    };
    ctx.run_ui(RawInput::default(), |ui| {
        ui.set_width(460.);
        let row = ui.scope(|ui| DefinitionPicker::row(ui, &hit, 173, true));
        assert!(
            (row.response.rect.height() - PickerRow::HEIGHT).abs() <= 0.5,
            "row was {} points high",
            row.response.rect.height()
        );
    })
    .textures_delta
    .clear();
    let mut picker = DefinitionPicker::found(FilesDefinitionsReport {
        session_id: SessionId::parse("test").unwrap(),
        session_revision: Revision::INITIAL,
        comparison: ComparisonIdentity {
            base: id.clone(),
            merge_base: id.clone(),
            head: id,
        },
        symbol: Some("execute".into()),
        path: None,
        scope: DefinitionScope::Auto,
        searched_unchanged: false,
        skipped_unchanged: 0,
        files_searched: 173,
        recommendation: None,
        definitions: vec![hit; 173],
        provenance: StateProvenance::Saved,
    });
    let mut action = None;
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
            |_| {
                if let Some(result) = picker.show(&ctx, Revision::INITIAL, None) {
                    action = Some(result);
                }
            },
        )
        .textures_delta
        .clear();
    }
    assert_eq!(
        action,
        Some(Action::Pick {
            number: 173,
            expected_view_revision: Revision::INITIAL
        })
    );
}
