use super::PaletteAction as Action;
use super::ReviewWindowState;
use super::SessionLauncherState;
use super::UiAction;
use super::markdown_panes;
use crate::domain::ClassView;
use crate::domain::DiffLayout;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::domain::RenderMode;
use crate::domain::ReviewStatus;
use crate::window_ipc::CommandInfo;
use teamy_git_review::hotkeys::ACTIONS;
use teamy_git_review::hotkeys::ActionId;
use teamy_git_review::hotkeys::HotkeyRegistry;
use teamy_git_review::hotkeys::ShellAction;

#[derive(Debug)]
pub(super) struct PaletteEntry {
    pub action: Action,
    pub section: &'static str,
    pub title: &'static str,
    pub shortcut: String,
    pub cli: &'static str,
    pub unavailable: Option<&'static str>,
}

impl PaletteEntry {
    fn new(
        action: Action,
        section: &'static str,
        title: &'static str,
        shortcut: &'static str,
        cli: &'static str,
    ) -> Self {
        Self {
            action,
            section,
            title,
            shortcut: shortcut.to_owned(),
            cli,
            unavailable: None,
        }
    }

    fn unless(mut self, ready: bool, reason: &'static str) -> Self {
        self.unavailable = (!ready).then_some(reason);
        self
    }

    pub fn resolve_shortcut(&mut self, registry: &HotkeyRegistry) {
        let id = match self.action {
            Action::Reader(action) => ActionId::Reader(action),
            Action::Compare => ActionId::Compare,
            Action::Reviews => ActionId::OpenReview,
            Action::Comment => ActionId::Comment,
            Action::Pick(LauncherPicker::Workspace | LauncherPicker::Projects) => {
                ActionId::FindRepository
            }
            Action::Submit => ActionId::Submit,
            Action::Refresh => ActionId::Shell(ShellAction::Refresh),
            _ => return,
        };
        self.shortcut = registry.shortcut(id);
    }

    pub fn info(&self) -> CommandInfo {
        CommandInfo {
            section: self.section.into(),
            title: self.title.into(),
            shortcut: (!self.shortcut.is_empty()).then(|| self.shortcut.clone()),
            cli: self.cli.into(),
            unavailable: self.unavailable.map(String::from),
        }
    }

    pub fn matches(&self, words: &str) -> bool {
        words.split_whitespace().all(|word| {
            [self.title, self.section, &self.shortcut, self.cli]
                .iter()
                .any(|s| s.to_ascii_lowercase().contains(word))
        })
    }

    pub fn launcher(form: &SessionLauncherState) -> Vec<Self> {
        use LauncherMode as Mode;
        use LauncherPicker as Picker;
        let find = if form.workspace.roots.is_empty() {
            Self::new(
                Action::Pick(Picker::Projects),
                "Workspace",
                "Find repository on this PC",
                "",
                "window launcher --picker projects",
            )
        } else {
            Self::new(
                Action::Pick(Picker::Workspace),
                "Workspace",
                "Find repository in workspace",
                "",
                "window launcher --picker workspace",
            )
        };
        let mut entries = vec![
            find,
            Self::compare(),
            Self::new(
                Action::Mode(Mode::Commits),
                "Review",
                "Compare commits",
                "",
                "window launcher --mode commits",
            ),
            Self::new(
                Action::Mode(Mode::Folders),
                "Review",
                "Compare folders",
                "",
                "window launcher --mode folders",
            ),
            Self::new(
                Action::Mode(Mode::Jars),
                "Review",
                "Compare two JAR files",
                "",
                "window launcher --mode jars",
            ),
            Self::new(
                Action::Mode(Mode::Github),
                "Review",
                "Open a GitHub pull request",
                "",
                "window launcher --mode github",
            ),
            Self::new(
                Action::Pick(Picker::WorkspaceFolder),
                "Workspace",
                "Add a folder",
                "",
                "window launcher --picker workspace-folder",
            ),
            Self::new(
                Action::Refresh,
                "Reviews",
                "Refresh recent reviews",
                "",
                "window reload",
            ),
            Self::new(
                Action::Submit,
                "Review",
                "Open review from form",
                "",
                "window submit",
            )
            .unless(form.ready(), "Complete the comparison first"),
        ];
        if let Some(entry) = Self::pairs(form) {
            entries.push(entry);
        }
        entries
    }

    fn pairs(form: &SessionLauncherState) -> Option<Self> {
        let (title, reason) = match form.mode {
            LauncherMode::Jars => (
                "Match JAR builds across versions",
                "Use two sample builds or a * folder in each path",
            ),
            LauncherMode::Folders if form.git_folder_base().is_none() => (
                if form.tag_prefixes().is_some() {
                    "Match release tags to folders"
                } else {
                    "Match subfolders or src directories"
                },
                "Choose the comparison roots first",
            ),
            _ => return None,
        };
        Some(
            Self::new(
                Action::Pick(LauncherPicker::Pairs),
                "Review",
                title,
                "",
                "window launcher --picker pairs",
            )
            .unless(form.can_match(), reason),
        )
    }

    fn compare() -> Self {
        Self::new(
            Action::Compare,
            "Reviews",
            "Compare saved reviews",
            "",
            "window compare",
        )
    }

    fn bound(
        binding: UiAction,
        section: &'static str,
        title: &'static str,
        cli: &'static str,
    ) -> Self {
        Self::new(Action::Reader(binding), section, title, "", cli)
    }

    fn for_binding(state: &ReviewWindowState, binding: UiAction) -> Self {
        use UiAction as A;
        let item = |section, title, cli| Self::bound(binding, section, title, cli);
        let selected = state.view.selected_file.is_some();
        let file =
            |section, title, cli| item(section, title, cli).unless(selected, "Open a file first");
        match binding {
            A::CopyFullPath | A::CopyRelativePath | A::GameTests => {
                Self::file_tools(state, binding)
            }
            A::ZoomIn => item("View", "Increase content font size", "zoom in"),
            A::ZoomOut => item("View", "Decrease content font size", "zoom out"),
            A::ResetZoom => item("View", "Reset content font size", "zoom reset"),
            A::BrowseHead => item("Files", "Browse pinned files", "window browse --resume"),
            A::FocusExplorer => item(
                "Files",
                "Focus Explorer rows",
                "window explorer focus --action current",
            )
            .unless(!state.matching_files.is_empty(), "No matching files"),
            A::FindFile => item("Files", "Find a changed file", "window filter --query"),
            A::SearchFiles => item("Search", "Search across changed files", "window search"),
            A::FindText => file("Search", "Find text in file", "window find"),
            A::NextMatch => file("Search", "Next match", "window find --direction next"),
            A::PreviousMatch => file(
                "Search",
                "Previous match",
                "window find --direction previous",
            ),
            A::ReviewChecks => item("Review", "Check filtered changes", "window checks"),
            A::FindSymbol => item("Source", "Find a symbol", "window definition"),
            A::GoToDefinition => item(
                "Source",
                "Go to definition at cursor",
                "window definition --at-cursor",
            )
            .unless(
                state.source_position().is_some(),
                "Open a source diff first",
            ),
            A::ExportDrafts => item("Drafts", "Export drafts as Markdown", "window export")
                .unless(!state.draft_groups.is_empty(), "Save a draft first")
                .unless(!state.editor.dirty, "Save or discard edits first"),
            A::ShowLinks => item("Search", "Browse Markdown links", "window links")
                .unless(state.markdown().is_some(), "Show rendered Markdown first"),
            A::FileOutline => Self::outline(state, ""),
            A::ToggleSplit | A::ToggleContext | A::ToggleWrap => Self::diff(state, binding),
            A::GoToLine | A::NextChange | A::PreviousChange => Self::jump(state, binding),
            A::NextChangedFile => {
                item("Files", "Next changed file", "window step --direction next")
            }
            A::PreviousChangedFile => item(
                "Files",
                "Previous changed file",
                "window step --direction previous",
            ),
            A::Back => item("History", "Go back", "window navigate --direction back")
                .unless(!state.history.back.is_empty(), "No earlier visits"),
            A::Forward => item(
                "History",
                "Go forward",
                "window navigate --direction forward",
            )
            .unless(!state.history.forward.is_empty(), "No later visits"),
            A::CloseTab => file("Tabs", "Close active tab", "window tab --action close"),
            A::CloseAllTabs => file("Tabs", "Close all tabs", "window tab --action close-all"),
            A::NextTab => file("Tabs", "Next tab", "window tab --action next"),
            A::PreviousTab => file("Tabs", "Previous tab", "window tab --action previous"),
            A::SaveDraft => Self::save(state, ""),
            A::ToggleReviewed => Self::mark(state, ""),
            A::MarkReviewedAndAdvance => file(
                "Review",
                "Mark file reviewed and advance",
                "window mark --status reviewed; window step --direction next",
            )
            .unless(!state.editor.dirty, "Save or discard edits first"),
            A::ToggleTree => Self::toggle_tree(state),
            A::RevealFile => file(
                "View",
                "Reveal current file in tree",
                "window explorer set --reveal",
            ),
            A::ToggleExplorer if state.view.explorer_visible => item(
                "View",
                "Hide changed files",
                "window explorer set --visibility hide",
            ),
            A::ToggleExplorer => item(
                "View",
                "Show changed files",
                "window explorer set --visibility show",
            ),
            A::ToggleDrafts if state.view.drafts_visible => {
                item("View", "Hide drafts", "window drafts set --visibility hide")
            }
            A::ToggleDrafts => item("View", "Show drafts", "window drafts set --visibility show"),
            A::ToggleRenderMode | A::ToggleMarkdownSplit => Self::render_mode(state, binding),
            A::ReloadFromStore => item("Reviews", "Reload saved state", "window reload"),
        }
    }

    fn file_tools(state: &ReviewWindowState, binding: UiAction) -> Self {
        use UiAction as A;
        let file = |section, title, cli| {
            Self::bound(binding, section, title, cli)
                .unless(state.view.selected_file.is_some(), "Open a file first")
        };
        match binding {
            A::CopyFullPath => file(
                "File",
                "Copy full path",
                "files path --session ID --path PATH",
            )
            .unless(
                state
                    .view
                    .selected_file
                    .as_ref()
                    .and_then(|p| state.path_details(p))
                    .is_some_and(|details| details.absolute_path.is_some()),
                "No working file on this side",
            ),
            A::CopyRelativePath => file(
                "File",
                "Copy relative path",
                "files path --session ID --path PATH",
            ),
            A::GameTests => file(
                "Tests",
                "Inspect GameTests",
                "gametest plan --session ID --path PATH",
            )
            .unless(
                state.game_test_revision().is_some(),
                "Open an updated GameTest source file first",
            ),
            _ => unreachable!("expected a path or test command"),
        }
    }

    fn toggle_tree(state: &ReviewWindowState) -> Self {
        let (title, cli) = if state.view.explorer_layout.is_list() {
            ("Show folder tree", "window explorer set --layout tree")
        } else {
            ("Show flat list", "window explorer set --layout list")
        };
        Self::bound(UiAction::ToggleTree, "View", title, cli)
    }

    fn jump(state: &ReviewWindowState, binding: UiAction) -> Self {
        let source = state.source_position().is_some();
        let preview = !source && state.can_preview_markdown();
        let (label, command) = match (binding, preview) {
            (UiAction::GoToLine, true) => (
                "Show source at a line or change",
                "window jump --line N --if-revision REV",
            ),
            (UiAction::NextChange, true) => (
                "Show source at first change",
                "window jump --change next --if-revision REV",
            ),
            (UiAction::PreviousChange, true) => (
                "Show source at last change",
                "window jump --change previous --if-revision REV",
            ),
            (UiAction::GoToLine, false) => ("Go to line or change", "window jump --line"),
            (UiAction::NextChange, false) => ("Next change", "window jump --change next"),
            (UiAction::PreviousChange, false) => {
                ("Previous change", "window jump --change previous")
            }
            _ => unreachable!("only line and change jumps are dispatched here"),
        };
        Self::new(Action::Reader(binding), "Source", label, "", command)
            .unless(source || preview, "Open a text file first")
    }

    fn outline(state: &ReviewWindowState, shortcut: &'static str) -> Self {
        let action = Action::Reader(UiAction::FileOutline);
        if let Some(class) = state.class_display() {
            Self::new(
                action,
                "Source",
                "Find changed JVM methods",
                shortcut,
                "window methods",
            )
            .unless(!class.methods.is_empty(), "No changed methods identified")
        } else if state.markdown().is_some() {
            Self::new(
                action,
                "Search",
                "Jump to Markdown heading",
                shortcut,
                "window links --headings",
            )
        } else {
            Self::new(
                action,
                "Source",
                "Show file outline",
                shortcut,
                "window definition --outline",
            )
            .unless(
                state.supports_definitions(),
                "Open a supported code file first",
            )
        }
    }

    fn diff(state: &ReviewWindowState, binding: UiAction) -> Self {
        let (title, cli) = if binding == UiAction::ToggleSplit {
            match state.view.diff.layout {
                DiffLayout::Unified => ("Show side-by-side diff", "window diff set --layout split"),
                DiffLayout::Split => ("Show unified diff", "window diff set --layout unified"),
            }
        } else if binding == UiAction::ToggleWrap {
            if state.wrapping() {
                ("Turn off word wrap", "window diff set --wrap off")
            } else {
                ("Turn on word wrap", "window diff set --wrap on")
            }
        } else if state.view.diff.context.is_none() {
            ("Fold unchanged lines", "window diff set --context 3")
        } else {
            ("Show all unchanged lines", "window diff set --full")
        };
        Self::new(Action::Reader(binding), "Source", title, "", cli).unless(
            state.source_position().is_some(),
            "Open a source diff first",
        )
    }

    fn save(state: &ReviewWindowState, shortcut: &'static str) -> Self {
        let entry = Self::new(
            Action::Reader(UiAction::SaveDraft),
            "Drafts",
            "Save draft locally",
            shortcut,
            "window editor --action save",
        );
        if state.editor.is_conflict {
            entry.unless(false, "Reload the latest draft first")
        } else {
            entry.unless(state.editor.dirty, "Edit a draft first")
        }
    }
    fn mark(state: &ReviewWindowState, shortcut: &'static str) -> Self {
        let (title, cli) = if state.review_progress().selected == Some(ReviewStatus::Reviewed) {
            ("Mark file as pending", "window mark --status pending")
        } else {
            ("Mark file as reviewed", "window mark --status reviewed")
        };
        let entry = Self::new(
            Action::Reader(UiAction::ToggleReviewed),
            "Review",
            title,
            shortcut,
            cli,
        );
        if state.editor.dirty {
            entry.unless(false, "Save or discard edits first")
        } else {
            entry.unless(state.view.selected_file.is_some(), "Open a file first")
        }
    }

    fn render_mode(state: &ReviewWindowState, binding: UiAction) -> Self {
        let mode = markdown_panes::alternate(
            state.view.render_mode,
            binding == UiAction::ToggleMarkdownSplit,
        );
        let (title, cli) = match mode {
            RenderMode::RenderedMarkdown => (
                "Show Markdown preview",
                "window render-mode set --mode rendered-markdown",
            ),
            RenderMode::PlainSource => (
                "Show Markdown source",
                "window render-mode set --mode plain-source",
            ),
            RenderMode::SplitMarkdown => (
                "Show Markdown source and preview together",
                "window render-mode set --mode split-markdown",
            ),
        };
        Self::new(Action::Reader(binding), "View", title, "", cli)
            .unless(state.can_preview_markdown(), "Open a Markdown file first")
    }

    pub fn review(state: &ReviewWindowState) -> Vec<Self> {
        let mut entries = vec![
            Self::new(
                Action::Reviews,
                "Reviews",
                "Start or resume a review",
                "",
                "window launcher",
            )
            .unless(!state.editor.dirty, "Save or discard edits first"),
        ];
        entries.push(Self::compare().unless(!state.editor.dirty, "Save or discard edits first"));
        entries.extend(ACTIONS.iter().filter_map(|spec| match spec.id {
            ActionId::Reader(action) => Some(Self::for_binding(state, action)),
            _ => None,
        }));
        entries.push(
            Self::new(
                Action::Comment,
                "Drafts",
                "Comment on selection",
                "",
                "window comment",
            )
            .unless(
                state.active_selection.is_some() && !state.editor.dirty,
                "Select head text with no pending edits",
            ),
        );
        if state.class_display().is_some() {
            for (view, label, cli) in [
                (
                    ClassView::Bytecode,
                    "View JVM bytecode",
                    "window class --class-view bytecode",
                ),
                (
                    ClassView::Source,
                    "View Java with Vineflower",
                    "window class --class-view source",
                ),
                (
                    ClassView::Raw,
                    "View raw class bytes",
                    "window class --class-view raw",
                ),
            ] {
                entries.push(Self::new(Action::Class(view), "Source", label, "", cli));
            }
        }
        entries.sort_by_key(|item| {
            (
                item.unavailable.is_some(),
                match item.section {
                    "Search" => 0,
                    "Files" => 1,
                    "Review" => 2,
                    "Source" => 3,
                    "View" => 4,
                    "History" => 5,
                    "Drafts" => 6,
                    "Tabs" => 7,
                    _ => 8,
                },
            )
        });
        entries
    }
}
