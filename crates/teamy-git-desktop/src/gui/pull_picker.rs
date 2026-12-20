use super::ChoiceList;
use crate::domain::ChoiceAction as Action;
use crate::window_ipc::ChoiceKind;
use crate::window_ipc::ChoiceRequest;
use crate::window_ipc::ChoiceSnapshot;
use crate::window_ipc::LauncherChoice;
use crate::window_ipc::PullListSnapshot;
use eyre::OptionExt;
use eyre::ensure;
use teamy_git_github::GithubApi;
use teamy_git_github::GithubRepository;
use teamy_git_github::PullRequestLink;
use teamy_git_github::PullSummary;

#[derive(Clone, Debug)]
pub(super) struct PullPicker {
    pub repo: GithubRepository,
    pub items: Vec<PullSummary>,
    pub list: ChoiceList,
    pub more: bool,
    page: u32,
}

impl PullPicker {
    pub fn load(repo: GithubRepository, input: &str) -> eyre::Result<Self> {
        let mut picker = Self::new(repo);
        picker.next_page()?;
        if let Ok(pull) = PullRequestLink::parse(input) {
            picker
                .list
                .focus_match(|i| picker.items[i].number == pull.number);
        }
        Ok(picker)
    }

    pub fn new(repo: GithubRepository) -> Self {
        Self {
            repo,
            items: Vec::new(),
            page: 0,
            more: true,
            list: ChoiceList::new(0),
        }
    }

    pub fn next_page(&mut self) -> eyre::Result<()> {
        ensure!(self.more, "All available pull requests are loaded.");
        let page = self.page.checked_add(1).ok_or_eyre("Page limit reached.")?;
        self.append(GithubApi::public()?.list(&self.repo, page)?);
        Ok(())
    }

    pub fn append(&mut self, results: Vec<PullSummary>) {
        let first = self.items.len();
        self.more = results.len() == GithubApi::PAGE_SIZE;
        self.page += 1;
        for item in results {
            if !self.items.iter().any(|p| p.number == item.number) {
                self.items.push(item);
            }
        }
        let former = self.list.current();
        self.filter();
        if !self.list.focus_match(|i| i >= first)
            && let Some(old) = former
        {
            self.list.focus_match(|i| i == old);
        }
        self.list.focus = true;
    }

    pub fn filter(&mut self) {
        let items = &self.items;
        let needle = self.list.query.trim().to_lowercase();
        let link = PullRequestLink::parse(&needle).ok();
        self.list
            .filter(items.iter().enumerate().filter_map(|(index, p)| {
                if let Some(pull) = &link {
                    return (pull
                        .repository
                        .to_string()
                        .eq_ignore_ascii_case(&self.repo.to_string())
                        && p.number == pull.number)
                        .then_some(index);
                }
                let fields = format!(
                    "#{} {} {} {}",
                    p.number, p.title, p.head.label, p.base.label
                )
                .to_lowercase();
                needle
                    .split_whitespace()
                    .all(
                        |word| match word.strip_prefix('#').and_then(|n| n.parse::<u64>().ok()) {
                            Some(number) => number == p.number,
                            None => fields.contains(word),
                        },
                    )
                    .then_some(index)
            }));
    }

    pub fn current_link(&self) -> Option<PullRequestLink> {
        self.list.current().map(|i| PullRequestLink {
            repository: self.repo.clone(),
            number: self.items[i].number,
        })
    }

    pub fn snapshot(&self) -> ChoiceSnapshot {
        let pull = self.list.current().map(|i| &self.items[i]);
        ChoiceSnapshot {
            query: self.list.query.clone(),
            match_count: self.list.indices.len(),
            selected_number: self.list.number(),
            selected: self.current_link().map(|link| LauncherChoice {
                key: link.number.to_string(),
                value: link.url(),
                kind: ChoiceKind::PullRequest,
            }),
            location: None,
            pulls: Some(PullListSnapshot {
                repository: self.repo.to_string(),
                loaded: self.items.len(),
                more: self.more,
                title: pull.map(|p| p.title.clone()),
                head: pull.map(|p| p.head.label.clone()),
                base: pull.map(|p| p.base.label.clone()),
                draft: pull.map(|p| p.draft),
            }),
        }
    }

    pub fn apply(&mut self, request: &ChoiceRequest) -> eyre::Result<()> {
        ensure!(
            request.path.is_none(),
            "Use --path only when browsing a folder."
        );
        ensure!(
            !matches!(request.action, Action::UseCurrent | Action::Up),
            "Use --action open to review a pull request."
        );
        if let Some(query) = &request.query {
            self.list.query.clone_from(query);
            self.filter();
        }
        if let Some(key) = &request.to {
            let number = key
                .strip_prefix('#')
                .unwrap_or(key)
                .parse::<u64>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or_eyre("Use the pull request number with --to.")?;
            ensure!(
                self.list.focus_match(|i| self.items[i].number == number),
                "PR #{number} is not in the filtered results. Clear the filter or load more."
            );
        }
        self.list.navigate(request.action);
        self.list.focus = true;
        Ok(())
    }
}
