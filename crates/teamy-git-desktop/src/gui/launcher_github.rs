use super::LauncherAction as Action;
use super::SessionLauncherState;
use super::theme;
use crate::domain::LauncherPicker;
use eframe::egui::Id;
use eframe::egui::Key;
use eframe::egui::Margin;
use eframe::egui::Modifiers;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::text::CCursor;
use eframe::egui::text::CCursorRange;
use teamy_git_github::GithubRepository;
use teamy_git_github::PullRequestLink;

impl SessionLauncherState {
    pub(super) fn github_repository(&self) -> eyre::Result<GithubRepository> {
        PullRequestLink::parse(&self.github_url)
            .map(|p| p.repository)
            .or_else(|_| GithubRepository::parse_pull_list(&self.github_url))
    }

    pub(super) fn github_primary(&self) -> Option<Action> {
        if PullRequestLink::parse(&self.github_url).is_ok() {
            Some(Action::Open)
        } else {
            self.github_repository()
                .is_ok()
                .then_some(Action::Pick(LauncherPicker::Pulls))
        }
    }

    pub(super) fn github(&mut self, ui: &mut Ui, action: &mut Option<Action>, focus: bool) {
        let label = ui.label(theme::title("Public pull request or repository", 15.));
        let id = Id::new("github-review-input");
        let focused = ui.memory(|m| m.has_focus(id));
        let submit = ui.is_enabled()
            && focused
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let input = TextEdit::singleline(&mut self.github_url)
            .id(id)
            .desired_width(f32::INFINITY)
            .hint_text("Paste a GitHub PR link or enter owner/repository")
            .margin(Margin::symmetric(11, 9));
        let field = input.show(ui);
        let response = field.response.response.labelled_by(label.id);
        if focus && ui.is_enabled() {
            response.request_focus();
            let mut state = field.state;
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(self.github_url.chars().count()),
            )));
            state.store(ui.ctx(), id);
        }
        if response.changed() {
            self.form_error = None;
        }
        ui.add_space(4.);
        let palette = theme::palette(ui);
        let link = PullRequestLink::parse(&self.github_url).ok();
        let repo = self.github_repository().ok();
        let browse = || Action::Pick(LauncherPicker::Pulls);
        ui.horizontal_wrapped(|ui| {
            if let Some(pull) = &link {
                if theme::primary(ui, &format!("Open PR #{}   →", pull.number), true).clicked()
                    || submit
                {
                    *action = Some(Action::Open);
                }
                if theme::action(ui, "Browse PRs")
                    .on_hover_text(format!("Browse open pull requests in {}", pull.repository))
                    .clicked()
                {
                    *action = Some(browse());
                }
            } else if theme::primary(ui, "Browse PRs   →", repo.is_some())
                .on_disabled_hover_text("Enter a public GitHub repository or pull request first")
                .clicked()
                || (submit && repo.is_some())
            {
                *action = Some(browse());
            }
            if let Some(repo) = &repo {
                ui.label(theme::secondary(repo.to_string()).color(palette.accent_color()));
            }
        });
        ui.add_space(4.);
        if link.is_some() {
            ui.label(theme::secondary(
                "Enter opens this review. Browse PRs lists other open pull requests.",
            ));
        } else if repo.is_some() {
            ui.label(theme::secondary(
                "Enter lists open pull requests. Append # and a number to open a specific review.",
            ));
        } else if self.github_url.trim().is_empty() || response.has_focus() && !submit {
            ui.label(theme::secondary(
                "For example, owner/repository or owner/repository#123.",
            ));
        } else {
            ui.colored_label(
                palette.warning_color(),
                "Use a public GitHub link like https://github.com/owner/repository/pull/123 or enter owner/repository.",
            );
        }
        ui.label(theme::secondary(
            "Opening a PR downloads a pinned comparison. Saved reviews work offline.",
        ));
    }
}
