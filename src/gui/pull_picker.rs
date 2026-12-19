use super::LauncherAction;
use super::theme;
use eframe::egui::Align;
use eframe::egui::Atom;
use eframe::egui::Button;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use eframe::egui::ScrollArea;
use eframe::egui::TextEdit;
use eframe::egui::Ui;
use eframe::egui::vec2;
use teamy_git_github::GithubApi;
use teamy_git_github::GithubRepository;
use teamy_git_github::PullRequestLink;
use teamy_git_github::PullSummary;

#[derive(Clone, Debug)]
pub(super) struct PullPicker {
    repo: GithubRepository,
    items: Vec<PullSummary>,
    page: u32,
    more: bool,
    selected: usize,
    focus: bool,
}

impl PullPicker {
    pub fn load(repo: GithubRepository) -> eyre::Result<Self> {
        let mut picker = Self {
            repo,
            items: Vec::new(),
            page: 0,
            more: true,
            selected: 0,
            focus: true,
        };
        picker.next_page()?;
        Ok(picker)
    }

    pub fn next_page(&mut self) -> eyre::Result<()> {
        if self.more {
            let page = self.page + 1;
            let results = GithubApi::public()?.list(&self.repo, page)?;
            self.more = results.len() == GithubApi::PAGE_SIZE;
            self.page = page;
            for item in results {
                if !self.items.iter().any(|p| p.number == item.number) {
                    self.items.push(item);
                }
            }
        }
        Ok(())
    }

    fn matches(&self, query: &str) -> Vec<&PullSummary> {
        let needle = query.trim().to_lowercase();
        self.items
            .iter()
            .filter(|p| {
                if needle.is_empty() {
                    return true;
                }
                let fields = format!(
                    "#{} {} {} {}",
                    p.number, p.title, p.head.label, p.base.label
                )
                .to_lowercase();
                needle.split_whitespace().all(|word| fields.contains(word))
            })
            .collect()
    }

    pub fn count(&self, query: &str) -> usize {
        self.matches(query).len()
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        query: &mut String,
        action: &mut Option<LauncherAction>,
    ) -> Option<String> {
        ui.label(theme::secondary(format!(
            "{}    ·    Open pull requests",
            self.repo
        )));
        let input = ui.add(
            TextEdit::singleline(query)
                .margin(9)
                .desired_width(f32::INFINITY)
                .hint_text("Filter by number, title or branch"),
        );
        if self.focus {
            input.request_focus();
            self.focus = false;
        }
        let mut selected = if input.changed() { 0 } else { self.selected };
        let matches = self.matches(query);
        let count = matches.len();
        let enter = ui.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                selected = selected.saturating_add(1);
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                selected = selected.saturating_sub(1);
            }
            i.consume_key(Modifiers::NONE, Key::Enter)
        });
        selected = selected.min(count.saturating_sub(1));
        ui.add_space(6.);
        if count == 0 {
            ui.label(theme::secondary(if self.items.is_empty() {
                "No open pull requests"
            } else {
                "No matches on the loaded pages"
            }));
        }
        let mut picked = None;
        ScrollArea::vertical()
            .id_salt("pulls")
            .max_height((ui.available_height() - 64.).max(86.))
            .show(ui, |ui| {
                for (i, p) in matches.into_iter().enumerate() {
                    let status = if p.draft { "Draft   " } else { "" };
                    let label = format!(
                        "#{number}   {status}{title}",
                        number = p.number,
                        title = p.title
                    );
                    let info = format!("{}   →   {}", p.head.label, p.base.label);
                    let response = ui
                        .add(
                            Button::selectable(i == selected, (label, Atom::grow()))
                                .min_size(vec2(ui.available_width(), 38.))
                                .truncate(),
                        )
                        .on_hover_text(format!("{}\n{info}", p.title));
                    if i == selected && self.selected != selected {
                        response.scroll_to_me(Some(Align::Center));
                    }
                    if response.clicked() || (enter && i == selected) {
                        picked = Some(
                            PullRequestLink {
                                repository: self.repo.clone(),
                                number: p.number,
                            }
                            .url(),
                        );
                    }
                    ui.label(theme::secondary(info));
                    ui.add_space(6.);
                }
            });
        self.selected = selected;
        if self.more && ui.button("Load more").clicked() {
            *action = Some(LauncherAction::More);
        }
        picked
    }
}
