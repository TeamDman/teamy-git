use super::LauncherAction as Action;
use super::SessionLauncherState;
use super::theme;
use crate::domain::LauncherPicker;
use eframe::egui::Button;
use eframe::egui::Margin;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::vec2;
use teamy_git_github::GithubRepository;
use teamy_git_github::PullRequestLink;

impl SessionLauncherState {
    pub(super) fn github_repository(&self) -> eyre::Result<GithubRepository> {
        PullRequestLink::parse(&self.github_url)
            .map(|p| p.repository)
            .or_else(|_| GithubRepository::parse(&self.github_url))
    }

    pub(super) fn github(&mut self, ui: &mut Ui, action: &mut Option<Action>) -> bool {
        let label = ui.label(theme::title("Public pull request or repository", 15.));
        let mut typing = false;
        ui.horizontal(|ui| {
            let input = TextEdit::singleline(&mut self.github_url)
                .hint_text("Paste a GitHub PR link or owner/repository")
                .margin(Margin::symmetric(11, 9));
            let width = (ui.available_width() - 132.).max(75.);
            typing = ui
                .add_sized([width, 38.], input)
                .labelled_by(label.id)
                .has_focus();
            if ui
                .add_enabled(
                    self.github_repository().is_ok(),
                    Button::new("Browse PRs").min_size(vec2(118., 38.)),
                )
                .on_hover_text("List open pull requests from GitHub")
                .on_disabled_hover_text("Enter a GitHub repository or pull request first")
                .clicked()
            {
                *action = Some(Action::Pick(LauncherPicker::Pulls));
            }
        });
        ui.add_space(8.);
        let link = PullRequestLink::parse(&self.github_url);
        if let Ok(pull) = &link {
            ui.colored_label(
                theme::ACCENT,
                format!("{}    #{}", pull.repository, pull.number),
            );
        } else if let Ok(repository) = self.github_repository() {
            ui.label(theme::secondary(format!(
                "Browse PRs from {repository}, or append # and a PR number."
            )));
        } else if self.github_url.trim().is_empty() || typing {
            ui.label(theme::secondary(
                "Use a link, owner/repository#123 or a repository name.",
            ));
        } else {
            ui.colored_label(theme::WARNING,"Use a link like https://github.com/owner/repository/pull/123 or enter owner/repository#123.");
        }
        ui.add_space(6.);
        ui.label(theme::secondary("Opening a PR downloads a pinned comparison from GitHub. Saved reviews work offline. Drafts stay on this device."));
        link.is_ok()
    }
}
