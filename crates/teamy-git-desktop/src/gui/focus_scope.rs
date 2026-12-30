use super::ReviewGuiApp;
use super::teamy_git_route::TeamyGitRoute;
use teamy_git_review::hotkeys::HotkeyContext;

impl ReviewGuiApp {
    pub(super) fn hotkey_context(&self) -> HotkeyContext {
        if !self.can_show_commands()
            || self.commands.is_some()
            || self.hotkeys.shortcuts_suspended()
        {
            return HotkeyContext::Blocked;
        }
        if let Some(review) = &self.active {
            if review.state.active_selection.is_some() && !review.state.editor.dirty {
                HotkeyContext::Selection
            } else {
                HotkeyContext::Review
            }
        } else {
            match self.tabs.active() {
                TeamyGitRoute::Home | TeamyGitRoute::Reviews | TeamyGitRoute::Workspace => {
                    HotkeyContext::Launcher
                }
                TeamyGitRoute::CreateReview(_) => HotkeyContext::Form,
                _ => HotkeyContext::Other,
            }
        }
    }
}
