//! English presentation only. Neither persistence nor dispatch uses these strings.
use super::ActionId;
use super::ReviewAction;
use super::ShellAction;

impl ActionId {
    /// (category, display label) in the current UI language.
    #[must_use]
    pub const fn display(self) -> (&'static str, &'static str) {
        match self {
            Self::Reader(action) => match action {
                ReviewAction::NextChange => ("Review", "Next change"),
                ReviewAction::PreviousChange => ("Review", "Previous change"),
                ReviewAction::NextChangedFile => ("Review", "Next changed file"),
                ReviewAction::PreviousChangedFile => ("Review", "Previous changed file"),
                ReviewAction::ToggleReviewed => ("Review", "Toggle file review status (stay here)"),
                ReviewAction::MarkReviewedAndAdvance => {
                    ("Review", "Mark file reviewed and advance")
                }
                ReviewAction::ReviewChecks => ("Review", "Check filtered changes"),
                ReviewAction::ReloadFromStore => ("Review", "Reload saved state"),
                ReviewAction::Back => ("Navigation", "Go back"),
                ReviewAction::Forward => ("Navigation", "Go forward"),
                ReviewAction::CloseTab => ("Tabs", "Close active tab"),
                ReviewAction::CloseAllTabs => ("Tabs", "Close all tabs"),
                ReviewAction::NextTab => ("Tabs", "Next tab"),
                ReviewAction::PreviousTab => ("Tabs", "Previous tab"),
                ReviewAction::ToggleExplorer => ("View", "Toggle explorer"),
                ReviewAction::ToggleTree => ("View", "Toggle tree / list"),
                ReviewAction::RevealFile => ("View", "Reveal file in tree"),
                ReviewAction::ToggleSplit => ("View", "Toggle unified / side-by-side diff"),
                ReviewAction::ToggleWrap => ("View", "Toggle line wrapping"),
                ReviewAction::ToggleContext => ("View", "Toggle changed-only context"),
                ReviewAction::ToggleRenderMode => ("View", "Cycle render mode"),
                ReviewAction::ToggleMarkdownSplit => {
                    ("View", "Toggle Markdown source and preview split")
                }
                ReviewAction::SaveDraft => ("Drafts", "Save draft"),
                ReviewAction::ExportDrafts => ("Drafts", "Export drafts"),
                ReviewAction::ToggleDrafts => ("Drafts", "Toggle drafts drawer"),
                ReviewAction::FindText => ("Search", "Find text in file"),
                ReviewAction::SearchFiles => ("Search", "Search changed files"),
                ReviewAction::NextMatch => ("Search", "Next match"),
                ReviewAction::PreviousMatch => ("Search", "Previous match"),
                ReviewAction::FindFile => ("Search", "Find changed file"),
                ReviewAction::FocusExplorer => ("Navigation", "Focus file explorer"),
                ReviewAction::BrowseHead => ("Navigation", "Browse pinned files"),
                ReviewAction::FindSymbol => ("Source", "Find symbol (review)"),
                ReviewAction::GoToDefinition => ("Source", "Go to definition"),
                ReviewAction::FileOutline => ("Source", "File outline"),
                ReviewAction::ShowLinks => ("Source", "Browse Markdown links"),
                ReviewAction::GoToLine => ("Source", "Go to line"),
                ReviewAction::CopyFullPath => ("File", "Copy full path"),
                ReviewAction::CopyRelativePath => ("File", "Copy relative path"),
                ReviewAction::ZoomIn => ("View", "Increase content font size"),
                ReviewAction::ZoomOut => ("View", "Decrease content font size"),
                ReviewAction::ResetZoom => ("View", "Reset content font size"),
                ReviewAction::GameTests => ("Tests", "Inspect GameTests"),
            },
            Self::Commands => ("Commands", "Open command palette"),
            Self::Compare => ("Review", "Compare saved reviews"),
            Self::OpenReview => ("Review", "Start or resume review"),
            Self::Comment => ("Drafts", "Comment on selection"),
            Self::Submit => ("Review", "Submit new review form"),
            Self::FindRepository => ("Workspace", "Find repository"),
            Self::Shell(action) => match action {
                ShellAction::Address => ("Navigation", "Focus address bar"),
                ShellAction::ToggleNavigationBars => ("Navigation", "Toggle navigation bars"),
                ShellAction::ToggleTabLabels => ("Tabs", "Toggle tab labels"),
                ShellAction::ToggleTabs => ("Tabs", "Show / hide tabs"),
                ShellAction::ToggleNavLabels => ("Navigation", "Toggle resource nav labels"),
                ShellAction::ToggleNav => ("Navigation", "Show / hide resource nav"),
                ShellAction::ReopenTab => ("Tabs", "Reopen closed tab"),
                ShellAction::DuplicateTab => ("Tabs", "Duplicate tab"),
                ShellAction::NewTab => ("Tabs", "New tab"),
                ShellAction::CloseTab => ("Tabs", "Close shell tab"),
                ShellAction::Refresh => ("Tabs", "Refresh shell tab"),
                ShellAction::NextTab => ("Tabs", "Next shell tab"),
                ShellAction::PreviousTab => ("Tabs", "Previous shell tab"),
                ShellAction::Back => ("Navigation", "Back in shell history"),
                ShellAction::Forward => ("Navigation", "Forward in shell history"),
            },
        }
    }
}
