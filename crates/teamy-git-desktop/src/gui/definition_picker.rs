use super::PickerList;
use super::PickerRow;
use super::theme;
use crate::domain::DefinitionScope;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::operations::ChangedFileReport;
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
    scope: DefinitionScope,
    pub side: DiffSide,
    pub result: Option<FilesDefinitionsReport>,
    matching: Vec<usize>,
    list: PickerList,
    focus: bool,
    pub error: Option<String>,
}

impl DefinitionPicker {
    pub fn prompt(side: DiffSide) -> Self {
        Self {
            side,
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
            side: report.side,
            scope: report.scope,
            focus: report.path.is_some() && report.symbol.is_none(),
            matching: (0..report.definitions.len()).collect(),
            result: Some(report),
            error: None,
        }
    }

    pub fn apply_outline(&mut self, query: String) {
        self.query = query;
        self.refilter();
    }

    fn refilter(&mut self) {
        let Some(report) = &self.result else {
            return;
        };
        let matches = FilesDefinitionsReport::outline_filter(&self.query);
        self.matching.clear();
        self.matching.extend(
            report
                .definitions
                .iter()
                .enumerate()
                .filter(|(_, hit)| matches(hit))
                .map(|(i, _)| i),
        );
        self.list = PickerList::at(0);
        self.error = None;
    }

    pub fn hit(&self, number: usize) -> Option<&DefinitionMatch> {
        let index = *self.matching.get(number.checked_sub(1)?)?;
        self.result.as_ref()?.definitions.get(index)
    }

    pub fn reveal(&mut self, number: usize) {
        self.list = PickerList::at(number.saturating_sub(1));
        self.error = None;
    }

    pub fn snapshot(&self) -> DefinitionPickerSnapshot {
        let result = self.result.as_ref();
        let match_count = result.map_or(0, |_| self.matching.len());
        DefinitionPickerSnapshot {
            symbol: result.and_then(|r| r.symbol.clone()),
            path: result.and_then(|r| r.path.clone()),
            files_searched: result.map_or(0, |r| r.files_searched),
            scope: self.scope,
            side: self.side,
            searched_unchanged: result.is_some_and(|r| r.searched_unchanged),
            skipped_unchanged: result.map_or(0, |r| r.skipped_unchanged),
            selected: self.hit(self.list.selected + 1).cloned().map(Box::new),
            total_count: result.map_or(0, |r| r.definitions.len()),
            outline_query: result.and_then(|r| r.path.as_ref().map(|_| self.query.clone())),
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
        caller: Option<(&RepoRelativePath, usize)>,
        full_tree: bool,
        file: Option<&ChangedFileReport>,
    ) -> Option<Action> {
        let palette = theme::palette_from_ctx(ctx);
        let outline = self.result.as_ref().is_some_and(|r| r.path.is_some());
        let modal = theme::picker_modal(ctx, "definition-search")
            .frame(
                Frame::window(&ctx.global_style())
                    .inner_margin(20.)
                    .fill(palette.canvas_color()),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 108.).min(676.));
                let side = self.header(ui,outline,file);
                ui.add_space(5.);
                let mut action = if outline { self.outline_input(ui) } else { self.input(ui) };
                let scope_changed = full_tree && !outline && self.scope_controls(ui);
                if let Some(side) = side && outline {
                    return Some(Action::FilterOutline { side: Some(side), query: self.query.clone() });
                }
                if let Some(side) = side {
                    self.side = side;
                    if self.scope.pinned_side().is_some() {
                        self.scope = self.full_scope();
                    }
                }
                if scope_changed || side.is_some() {
                    self.result = None;
                    self.error = None;
                    if !self.query.trim().is_empty() {
                        action = Some(self.search());
                    }
                }
                if let Some(error) = &self.error {
                    ui.colored_label(palette.warning_color(), error);
                }
                if let Some(result) = &self.result {
                    let count = self.matching.len();
                    if let Some(request) = Self::summary(ui, result, caller, count) {
                        action = Some(request);
                    }
                    if count == 0 {
                        ui.label(theme::secondary(if outline && !result.definitions.is_empty() {
                            "No matching declarations. Clear the filter to see the whole outline."
                        } else if outline {
                            "No declarations found in this file."
                        } else if !full_tree {
                            "No declaration in the saved changes. This snapshot contains changed paths only."
                        } else if result.scope == DefinitionScope::Changed && result.path.is_none() {
                            "No declaration in the changes. Try All files to include unchanged files."
                        } else {
                            "No matching declaration in these files. Check the spelling or look in a dependency."
                        }));
                    } else if let Some(number) = self.results(ui) {
                        action = Some(Action::Pick { number, expected_view_revision: revision });
                    }
                } else {
                    ui.label(theme::secondary("Enter an exact Java, Rust, JavaScript or TypeScript name. Case matters."));
                    if !full_tree {
                        ui.label(theme::secondary("This snapshot contains changed paths only."));
                    }
                }
                action
            });
        if modal.should_close() {
            Some(Action::Dismiss)
        } else {
            modal.inner
        }
    }

    fn header(
        &self,
        ui: &mut Ui,
        outline: bool,
        file: Option<&ChangedFileReport>,
    ) -> Option<DiffSide> {
        let mut side = self.side;
        ui.horizontal(|ui| {
            let title = if outline {
                "File outline"
            } else {
                "Go to definition"
            };
            ui.label(theme::title(title, 21.));
            ui.separator();
            for (pin, label, hint) in [
                (
                    DiffSide::Base,
                    "Base",
                    "Search the merge base using original paths",
                ),
                (
                    DiffSide::Head,
                    "Head",
                    "Search the head using current paths",
                ),
            ] {
                let available = !outline || file.is_none_or(|f| f.path_on(pin).is_some());
                ui.add_enabled_ui(available, |ui| {
                    ui.selectable_value(&mut side, pin, label)
                        .on_hover_text(hint)
                        .on_disabled_hover_text("The selected file is absent on this side.");
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new("Close   Esc").frame_when_inactive(false))
                    .clicked()
                {
                    ui.close();
                }
            });
        });
        (side != self.side).then_some(side)
    }

    fn full_scope(&self) -> DefinitionScope {
        match self.side {
            DiffSide::Base => DefinitionScope::Base,
            DiffSide::Head => DefinitionScope::Head,
        }
    }

    fn scope_controls(&mut self, ui: &mut Ui) -> bool {
        let before = self.scope;
        ui.horizontal(|ui| {
            for (value, label, tip) in [
                (
                    DefinitionScope::Auto,
                    "Changes first",
                    "Try the changes, then unchanged files if there are no matches.",
                ),
                (
                    DefinitionScope::Changed,
                    "Changes only",
                    "Search changed files on this side only.",
                ),
                (
                    self.full_scope(),
                    "All files",
                    "Include unchanged files even when there is a match in the diff.",
                ),
            ] {
                ui.selectable_value(&mut self.scope, value, label)
                    .on_hover_text(tip);
            }
        });
        self.scope != before
    }

    fn search(&self) -> Action {
        Action::Search {
            scope: self.scope,
            side: self.side,
            symbol: self.query.trim().into(),
            jump_if_unique: None,
        }
    }

    fn summary(
        ui: &mut Ui,
        result: &FilesDefinitionsReport,
        caller: Option<(&RepoRelativePath, usize)>,
        count: usize,
    ) -> Option<Action> {
        let mut action = None;
        let scope = result.path.as_ref().map_or_else(
            || {
                let kind = if result.searched_unchanged {
                    "pinned"
                } else {
                    "changed"
                };
                let label = format!("{} {kind} source files", result.files_searched);
                if result.skipped_unchanged > 0 {
                    format!("{label}  ·  {} skipped", result.skipped_unchanged)
                } else {
                    label
                }
            },
            |p| theme::compact_repo_path(p.as_str(), 64),
        );
        ui.horizontal(|ui| {
            if count > 1 && result.symbol.is_some() {
                if let Some(advice) = &result.recommendation {
                    let label = advice.decision.suggested_number.map_or_else(|| "No agreement".to_owned(), |n| format!("Julia suggests #{n}"));
                    ui.label(theme::secondary(label).color(theme::palette(ui).accent_color()))
                        .on_hover_text(format!("Local suggestion for {} line {}. Check the declaration before using it.", advice.from, advice.line));
                } else {
                    let reason = FilesDefinitionsOperation::can_rank(result).err().map(|e| e.to_string())
                        .or_else(|| caller.is_none().then(|| "Select a source line containing the name on this side, then search again.".to_owned()));
                    let response = ui.add_enabled(reason.is_none(), Button::new("Suggest locally"));
                    if response.clicked() {
                        action = Some(Action::Rank);
                    }
                    if let Some(hint) = reason {
                        response.on_disabled_hover_text(hint);
                    } else if let Some((path, line)) = caller {
                        response.on_hover_text(format!("Ask teamy-llm to compare the declaration labels with {} line {line} and up to six previous lines. Runs locally on the CPU.", path.file_name()));
                    }
                }
                ui.separator();
            }
            let plural = if count == 1 { "match" } else { "matches" };
            let summary = if result.path.is_some() {
                let noun = if result.definitions.len() == 1 { "declaration" } else { "declarations" };
                format!("{count} of {} {noun}", result.definitions.len())
            } else {
                format!("{count} {plural}")
            };
            ui.add(Label::new(theme::secondary(format!("{summary}   ·   {scope}"))).truncate()).on_hover_text(scope);
        });
        action
    }

    fn outline_input(&mut self, ui: &mut Ui) -> Option<Action> {
        ui.horizontal(|ui| {
            let output = ui.add(
                PickerList::query_field(ui, &mut self.query)
                    .hint_text("Filter symbols, types or template branches")
                    .char_limit(FilesDefinitionsReport::QUERY_LIMIT)
                    .margin(8)
                    .desired_width((ui.available_width() - 136.).max(120.)),
            );
            if self.focus {
                output.request_focus();
                self.focus = false;
            }
            if output.changed() {
                self.query.retain(|c| !c.is_control());
                self.refilter();
            }
            ui.add(Button::new("Find symbol").min_size(vec2(120., 34.)))
                .on_hover_text(super::keybinding::hint(
                    ui,
                    super::UiAction::FindSymbol,
                    "Look up a name across files",
                ))
                .clicked()
                .then_some(Action::PromptOn { side: self.side })
        })
        .inner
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
                action = Some(self.search());
            }
            if ui
                .add(Button::new("File outline").min_size(vec2(104., 34.)))
                .on_hover_text(super::keybinding::hint(
                    ui,
                    super::UiAction::FileOutline,
                    "List declarations in the selected file",
                ))
                .clicked()
            {
                action = Some(Action::FilterOutline {
                    side: Some(self.side),
                    query: String::new(),
                });
            }
        });
        action
    }

    fn outline_height(ui: &Ui) -> f32 {
        ui.ctx().viewport_rect().height() - 230.
    }

    fn results(&mut self, ui: &mut Ui) -> Option<usize> {
        let report = self.result.as_ref()?;
        let hits = &report.definitions;
        if report.path.is_some() {
            return self
                .list
                .show_with_height(
                    ui,
                    self.matching.len(),
                    Self::outline_height(ui),
                    PickerRow::WRAPPED_HEIGHT,
                    true,
                    |ui, i, selected| {
                        Self::outline_row(ui, &hits[self.matching[i]], i + 1, selected)
                    },
                )
                .map(|i| i + 1);
        }
        self.list
            .show(
                ui,
                self.matching.len(),
                ui.ctx().viewport_rect().height() - 265.,
                true,
                |ui, i, selected| Self::row(ui, &hits[self.matching[i]], i + 1, selected),
            )
            .map(|i| i + 1)
    }

    fn outline_row(ui: &mut Ui, hit: &DefinitionMatch, number: usize, selected: bool) -> bool {
        let decl = &hit.declaration;
        let mut parts = Vec::with_capacity(3);
        if let Some(params) = &decl.parameters {
            parts.push(params.as_str());
        }
        if let Some(parent) = &decl.container
            && parent != &decl.name
        {
            parts.push(parent.as_str());
        }
        if let Some(branch) = &decl.template_branch {
            parts.push(branch.as_str());
        }
        if parts.is_empty() {
            parts.push(hit.path.file_name());
        }
        let detail = parts.join("   ·   ");
        let kind = Self::kind(hit);
        PickerRow {
            number,
            kind: &kind,
            title: &decl.name,
            detail: &detail,
            location: &format!("Line {}", decl.line),
            tip: &format!(
                "{}\n{}\n{}:{}:{}",
                decl.signature(),
                detail,
                hit.path,
                decl.line,
                decl.column
            ),
        }
        .wrapped(ui, selected)
    }

    fn kind(hit: &DefinitionMatch) -> String {
        let label = hit.declaration.kind.label();
        if hit.template {
            format!("{label} · template")
        } else {
            label.to_owned()
        }
    }

    fn row(ui: &mut Ui, hit: &DefinitionMatch, number: usize, selected: bool) -> bool {
        let decl = &hit.declaration;
        let title = decl.signature();
        let kind = Self::kind(hit);
        let position = if hit.unchanged {
            format!("Unchanged   ·   Line {}", decl.line)
        } else {
            format!("Line {}", decl.line)
        };
        let detail = if let Some(arm) = &decl.template_branch {
            format!("{arm}   ·   {}", hit.path.file_name())
        } else {
            theme::compact_repo_path(hit.path.as_str(), 56)
        };
        PickerRow {
            number,
            kind: &kind,
            title: &title,
            detail: &detail,
            location: &position,
            tip: &format!(
                "{title}\n{detail}\n{}:{}:{}",
                hit.path, decl.line, decl.column
            ),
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
    let mut picker = DefinitionPicker::prompt(DiffSide::Base);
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
                if let Some(action) = picker.show(&ctx, revision, None, true, None) {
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
            side: DiffSide::Base,
            scope: DefinitionScope::Auto,
            symbol: "load".into(),
            jump_if_unique: None
        }]
    );
}

#[cfg(test)]
fn picker_fixture() -> DefinitionPicker {
    use crate::domain::BlobId;
    use crate::domain::ComparisonIdentity;
    use crate::domain::GitObjectId;
    use crate::domain::SessionId;
    use crate::domain::StateProvenance;
    use teamy_git_symbols::Declaration;
    use teamy_git_symbols::DeclarationKind;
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
            parameters: None,
            template_branch: None,
            line: 37,
            column: 1,
            byte_start: 50,
            byte_end: 57,
        },
    };
    DefinitionPicker::found(FilesDefinitionsReport {
        side: DiffSide::Head,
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
        total_count: 173,
        outline_query: None,
        recommendation: None,
        definitions: vec![hit; 173],
        provenance: StateProvenance::Saved,
    })
}

#[test]
fn typing_filters_the_outline_in_place_and_enter_uses_visible_numbers() {
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    let mut report = picker_fixture().result.unwrap();
    report.symbol = None;
    report.path = Some(report.definitions[0].path.clone());
    report.files_searched = 1;
    for (i, ty) in [(7, "(List<Panel>)"), (83, "(Panel)")] {
        let decl = &mut report.definitions[i].declaration;
        decl.parameters = Some(ty.into());
        decl.line = i + 1;
    }
    let mut picker = DefinitionPicker::found(report);
    let ctx = Context::default();
    theme::configure(&ctx);
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let mut actions = Vec::new();
    for events in [
        vec![],
        vec![],
        vec![Event::Text("method pa".into())],
        vec![key(Key::ArrowDown)],
        vec![Event::Text("nel".into())],
        vec![key(Key::ArrowUp)],
        vec![key(Key::Enter)],
        vec![],
    ] {
        ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |_| {
                if let Some(result) = picker.show(&ctx, Revision::INITIAL, None, true, None) {
                    actions.push(result);
                }
            },
        )
        .textures_delta
        .clear();
    }
    let snapshot = picker.snapshot();
    assert_eq!(snapshot.outline_query.as_deref(), Some("method panel"));
    assert_eq!((snapshot.match_count, snapshot.total_count), (2, 173));
    assert_eq!(snapshot.selected.unwrap().declaration.line, 84);
    assert!(picker.hit(3).is_none());
    assert_eq!(
        actions,
        [Action::Pick {
            number: 2,
            expected_view_revision: Revision::INITIAL
        }]
    );
}

#[test]
fn outline_filter_stays_in_one_place_when_the_list_empties() {
    use eframe::egui::Memory;
    use eframe::egui::Pos2;
    use eframe::egui::RawInput;
    use eframe::egui::Rect;
    for size in [vec2(760., 460.), vec2(1180., 760.)] {
        let mut report = picker_fixture().result.unwrap();
        report.symbol = None;
        report.path = Some(report.definitions[0].path.clone());
        report.files_searched = 1;
        report.definitions[4].declaration.parameters = Some("(String)".into());
        let mut picker = DefinitionPicker::found(report);
        let ctx = Context::default();
        theme::configure(&ctx);
        let mut previous = None;
        for query in ["", "String", "NoMatch", ""] {
            picker.apply_outline(query.to_owned());
            for _ in 0..3 {
                ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..RawInput::default()
                    },
                    |_| {
                        assert!(
                            picker
                                .show(&ctx, Revision::INITIAL, None, true, None)
                                .is_none()
                        );
                    },
                )
                .textures_delta
                .clear();
            }
            let id = ctx.memory(Memory::focused).unwrap();
            let field = ctx.read_response(id).unwrap().rect;
            if let Some(initial) = previous.replace(field) {
                assert_eq!(initial, field);
            }
        }
    }
}

#[test]
fn declaration_cards_have_a_fixed_height_and_arrows_wrap_to_the_last_row() {
    use eframe::egui::Event;
    use eframe::egui::RawInput;
    let ctx = Context::default();
    theme::configure(&ctx);
    let mut picker = picker_fixture();
    let hit = picker.hit(1).unwrap();
    ctx.run_ui(RawInput::default(), |ui| {
        ui.set_width(460.);
        let row = ui.scope(|ui| DefinitionPicker::row(ui, hit, 173, true));
        assert!(
            (row.response.rect.height() - PickerRow::HEIGHT).abs() <= 0.5,
            "row was {} points high",
            row.response.rect.height()
        );
    })
    .textures_delta
    .clear();
    ctx.run_ui(RawInput::default(), |ui| {
        ui.set_width(460.);
        let row = ui.scope(|ui| DefinitionPicker::outline_row(ui, hit, 173, true));
        assert!(
            (row.response.rect.height() - PickerRow::WRAPPED_HEIGHT).abs() <= 0.5,
            "outline row was {} points high",
            row.response.rect.height()
        );
    })
    .textures_delta
    .clear();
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
                if let Some(result) = picker.show(&ctx, Revision::INITIAL, None, true, None) {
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
