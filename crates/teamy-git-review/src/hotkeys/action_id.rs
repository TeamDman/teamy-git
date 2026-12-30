use super::Scope;
use eyre::bail;
use std::str::FromStr;

/// Application commands, independent of presentation, input library and transport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReviewAction {
    Back,
    Forward,
    CloseTab,
    CloseAllTabs,
    NextTab,
    PreviousTab,
    ToggleExplorer,
    ToggleTree,
    RevealFile,
    ToggleSplit,
    ToggleWrap,
    SaveDraft,
    ToggleContext,
    FindText,
    SearchFiles,
    NextMatch,
    PreviousMatch,
    FindFile,
    FocusExplorer,
    BrowseHead,
    ReviewChecks,
    FindSymbol,
    GoToDefinition,
    FileOutline,
    ExportDrafts,
    ShowLinks,
    ToggleDrafts,
    ToggleReviewed,
    MarkReviewedAndAdvance,
    ToggleRenderMode,
    ToggleMarkdownSplit,
    NextChange,
    PreviousChange,
    GoToLine,
    NextChangedFile,
    PreviousChangedFile,
    ReloadFromStore,
    CopyFullPath,
    CopyRelativePath,
    GameTests,
    ZoomIn,
    ZoomOut,
    ResetZoom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShellAction {
    Address,
    ToggleNavigationBars,
    ToggleTabLabels,
    ToggleTabs,
    ToggleNavLabels,
    ToggleNav,
    ReopenTab,
    DuplicateTab,
    NewTab,
    CloseTab,
    Refresh,
    NextTab,
    PreviousTab,
    Back,
    Forward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActionId {
    Reader(ReviewAction),
    Commands,
    Compare,
    OpenReview,
    Comment,
    FindRepository,
    Submit,
    Shell(ShellAction),
}

// The wire names below are stable. Renaming a Rust variant or translating a label
// must never change keybindings.json. An empty default still exposes the action.
macro_rules! catalog {
    ($($id:ident $(($inner:path))? => ($wire:literal, $scope:ident, [$($key:literal),*]),)*) => {
        pub const ACTIONS: &[ActionSpec] = &[
            $(ActionSpec { id: ActionId::$id $(($inner))?, name: $wire, scope: Scope::$scope, defaults: &[$($key),*] },)*
        ];

        impl ActionId {
            /// Stable wire ID. Adding a variant must also add its catalog entry.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$id $(($inner))? => $wire,)*
                }
            }

            /// Activation scope for this action.
            #[must_use]
            pub const fn scope(self) -> Scope {
                match self {
                    $(Self::$id $(($inner))? => Scope::$scope,)*
                }
            }
        }
    };
}

#[derive(Clone, Copy, Debug)]
pub struct ActionSpec {
    pub id: ActionId,
    pub name: &'static str,
    pub scope: Scope,
    pub defaults: &'static [&'static str],
}

catalog! {
    Reader(ReviewAction::Back) => ("review.back", Review, []),
    Reader(ReviewAction::Forward) => ("review.forward", Review, []),
    Reader(ReviewAction::CloseTab) => ("review.closeTab", Review, []),
    Reader(ReviewAction::CloseAllTabs) => ("review.closeAllTabs", Review, []),
    Reader(ReviewAction::NextTab) => ("review.nextTab", Review, []),
    Reader(ReviewAction::PreviousTab) => ("review.previousTab", Review, []),
    Reader(ReviewAction::ToggleExplorer) => ("review.toggleExplorer", Review, ["Ctrl+Shift+E"]),
    Reader(ReviewAction::ToggleTree) => ("review.toggleTree", Review, ["Ctrl+Shift+L"]),
    Reader(ReviewAction::RevealFile) => ("review.revealFile", Review, ["Ctrl+Shift+R"]),
    Reader(ReviewAction::ToggleSplit) => ("review.toggleSplit", Review, ["Ctrl+Shift+S"]),
    Reader(ReviewAction::ToggleWrap) => ("review.toggleWrap", Review, ["Alt+Z"]),
    Reader(ReviewAction::SaveDraft) => ("review.saveDraft", Review, ["Ctrl+S"]),
    Reader(ReviewAction::ToggleContext) => ("review.toggleContext", Review, ["Alt+H"]),
    Reader(ReviewAction::FindText) => ("review.findText", Review, ["Ctrl+F"]),
    Reader(ReviewAction::SearchFiles) => ("review.searchFiles", Review, ["Ctrl+Shift+F"]),
    Reader(ReviewAction::NextMatch) => ("review.nextMatch", Review, ["F3"]),
    Reader(ReviewAction::PreviousMatch) => ("review.previousMatch", Review, ["Shift+F3"]),
    Reader(ReviewAction::FindFile) => ("review.findFile", Review, ["Ctrl+P"]),
    Reader(ReviewAction::FocusExplorer) => ("review.focusExplorer", Review, ["Ctrl+E"]),
    Reader(ReviewAction::BrowseHead) => ("review.browseHead", Review, ["Ctrl+U"]),
    Reader(ReviewAction::ReviewChecks) => ("review.reviewChecks", Review, ["F8"]),
    Reader(ReviewAction::FindSymbol) => ("review.findSymbol", Review, ["Ctrl+T"]),
    Reader(ReviewAction::GoToDefinition) => ("review.goToDefinition", Review, ["F12"]),
    Reader(ReviewAction::FileOutline) => ("review.fileOutline", Review, ["Ctrl+Shift+O"]),
    Reader(ReviewAction::ExportDrafts) => ("review.exportDrafts", Review, ["Ctrl+Shift+X"]),
    Reader(ReviewAction::ShowLinks) => ("review.showLinks", Review, ["Ctrl+K"]),
    Reader(ReviewAction::ToggleDrafts) => ("review.toggleDrafts", Review, ["Ctrl+Shift+D"]),
    Reader(ReviewAction::ToggleReviewed) => ("review.toggleReviewed", Review, ["V"]),
    Reader(ReviewAction::MarkReviewedAndAdvance) => ("review.markReviewedAndAdvance", Review, ["Shift+V"]),
    Reader(ReviewAction::ToggleRenderMode) => ("review.toggleRenderMode", Review, ["Ctrl+Shift+M"]),
    Reader(ReviewAction::ToggleMarkdownSplit) => ("review.toggleMarkdownSplit", Review, ["Alt+M"]),
    Reader(ReviewAction::NextChange) => ("review.nextChange", Review, ["F7"]),
    Reader(ReviewAction::PreviousChange) => ("review.previousChange", Review, ["Shift+F7"]),
    Reader(ReviewAction::GoToLine) => ("review.goToLine", Review, ["Ctrl+G"]),
    Reader(ReviewAction::NextChangedFile) => ("review.nextChangedFile", Review, ["`"]),
    Reader(ReviewAction::PreviousChangedFile) => ("review.previousChangedFile", Review, ["Shift+`"]),
    Reader(ReviewAction::ReloadFromStore) => ("review.reloadFromStore", Review, ["Ctrl+R"]),
    Reader(ReviewAction::CopyFullPath) => ("review.copyFullPath", Review, []),
    Reader(ReviewAction::CopyRelativePath) => ("review.copyRelativePath", Review, []),
    Reader(ReviewAction::GameTests) => ("review.gameTests", Review, []),
    Reader(ReviewAction::ZoomIn) => ("review.zoomIn", Review, ["Ctrl+Equals", "Ctrl+Plus", "Ctrl+Shift+Equals", "Ctrl+Shift+Plus"]),
    Reader(ReviewAction::ZoomOut) => ("review.zoomOut", Review, ["Ctrl+Minus"]),
    Reader(ReviewAction::ResetZoom) => ("review.resetZoom", Review, ["Ctrl+0"]),
    Commands => ("window.commands", Window, ["F1","Ctrl+Shift+P"]),
    Compare => ("window.compare", Window, ["F6"]),
    OpenReview => ("review.open", Review, ["Ctrl+O"]),
    Comment => ("review.comment", Selection, ["Ctrl+Enter"]),
    FindRepository => ("workspace.findRepository", Launcher, ["Ctrl+P"]),
    Submit => ("launcher.submit", Form, ["Ctrl+Enter"]),
    Shell(ShellAction::Address) => ("shell.address", Window, ["Ctrl+L"]),
    Shell(ShellAction::ToggleNavigationBars) => ("shell.toggleNavigationBars", Window, ["F10"]),
    Shell(ShellAction::ToggleTabLabels) => ("shell.toggleTabLabels", Window, ["Ctrl+B"]),
    Shell(ShellAction::ToggleTabs) => ("shell.toggleTabs", Window, ["Ctrl+Shift+B"]),
    Shell(ShellAction::ToggleNavLabels) => ("shell.toggleNavLabels", Window, ["Ctrl+H"]),
    Shell(ShellAction::ToggleNav) => ("shell.toggleNav", Window, ["Ctrl+Shift+H"]),
    Shell(ShellAction::ReopenTab) => ("shell.reopenTab", Window, ["Ctrl+Shift+T"]),
    Shell(ShellAction::DuplicateTab) => ("shell.duplicateTab", Window, ["Ctrl+Shift+K"]),
    Shell(ShellAction::NewTab) => ("shell.newTab", OutsideReview, ["Ctrl+T"]),
    Shell(ShellAction::CloseTab) => ("shell.closeTab", Window, ["Ctrl+W"]),
    Shell(ShellAction::Refresh) => ("shell.refresh", OutsideReview, ["Ctrl+R"]),
    Shell(ShellAction::NextTab) => ("shell.nextTab", Window, ["Ctrl+Tab"]),
    Shell(ShellAction::PreviousTab) => ("shell.previousTab", Window, ["Ctrl+Shift+Tab"]),
    Shell(ShellAction::Back) => ("shell.back", Window, ["Alt+Left"]),
    Shell(ShellAction::Forward) => ("shell.forward", Window, ["Alt+Right"]),
}

impl ActionId {
    #[must_use]
    pub const fn editable(self) -> bool {
        !matches!(self, Self::Shell(_))
    }
}

impl FromStr for ActionId {
    type Err = eyre::Report;

    fn from_str(value: &str) -> eyre::Result<Self> {
        if let Some(spec) = ACTIONS.iter().find(|entry| entry.name == value) {
            return Ok(spec.id);
        }
        bail!("Unknown action '{value}'. See teamy-git hotkeys actions");
    }
}
