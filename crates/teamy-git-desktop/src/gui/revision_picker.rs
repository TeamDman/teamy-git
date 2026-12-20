use super::LauncherScreen;
use super::SelectionList;
use crate::domain::GitObjectId;
use crate::domain::LauncherMode;
use crate::domain::RevisionKind;
use crate::domain::RevisionPickerAction as Action;
use crate::operations::RepoInspectOperation;
use crate::operations::RepoInspectReport;
use crate::operations::RevisionFilter;
use crate::window_ipc::CommitFormSnapshot;
use crate::window_ipc::RevisionChoice;
use crate::window_ipc::RevisionPickerRequest;
use crate::window_ipc::RevisionPickerSnapshot;
use eyre::OptionExt;
use eyre::ensure;
use std::mem;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RevisionRow {
    Reference(usize),
    Commit(usize),
}

/// Keep the unfiltered page for previous/next history and first-parent
/// comparisons. The next *match* need not be the commit's parent.
#[derive(Debug, Clone)]
pub(super) struct RevisionPage {
    pub report: RepoInspectReport,
    pub from: String,
    pub query: String,
    pub kind: RevisionKind,
    pub matches: Vec<RevisionRow>,
    pub selected: usize,
    pub reveal: bool,
    pub rows_per_page: usize,
}

impl RevisionPage {
    fn new(report: RepoInspectReport, from: String, kind: RevisionKind) -> Self {
        let mut page = Self {
            report,
            from,
            kind,
            query: String::new(),
            matches: Vec::new(),
            selected: 0,
            reveal: true,
            rows_per_page: 1,
        };
        page.filter();
        page
    }

    pub fn filter(&mut self) {
        let filter = RevisionFilter::new(&self.query);
        self.matches.clear();
        if self.kind.includes(RevisionKind::Commit) {
            self.matches.extend(
                self.report
                    .commits
                    .iter()
                    .enumerate()
                    .filter(|(_, commit)| filter.commit(commit))
                    .map(|(i, _)| RevisionRow::Commit(i)),
            );
        }
        if self.kind != RevisionKind::Commit {
            self.matches.extend(
                self.report
                    .references
                    .iter()
                    .enumerate()
                    .filter(|(_, name)| {
                        self.kind.includes(RevisionKind::reference(name)) && filter.reference(name)
                    })
                    .map(|(i, _)| RevisionRow::Reference(i)),
            );
        }
        self.select(0);
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index.min(self.matches.len().saturating_sub(1));
        self.reveal = true;
    }

    pub fn value(&self, row: RevisionRow) -> &str {
        match row {
            RevisionRow::Reference(i) => &self.report.references[i],
            RevisionRow::Commit(i) => self.report.commits[i].id.as_str(),
        }
    }

    pub fn first_parent(&self, i: usize) -> Option<&GitObjectId> {
        self.report
            .commits
            .get(i + 1)
            .map(|commit| &commit.id)
            .or(self.report.next.as_ref())
    }

    pub fn current(&self) -> Option<RevisionRow> {
        self.matches.get(self.selected).copied()
    }

    fn selected_choice(&self) -> Option<RevisionChoice> {
        let row = self.current()?;
        let value = self.value(row).to_owned();
        let (kind, commit, first_parent) = match row {
            RevisionRow::Reference(_) => (RevisionKind::reference(&value), None, None),
            RevisionRow::Commit(i) => (
                RevisionKind::Commit,
                Some(self.report.commits[i].clone()),
                self.first_parent(i).cloned(),
            ),
        };
        Some(RevisionChoice {
            kind,
            value,
            commit,
            first_parent,
        })
    }

    fn snapshot(&self) -> RevisionPickerSnapshot {
        RevisionPickerSnapshot {
            repo_path: self.report.repo_path.clone(),
            from: self.from.clone(),
            query: self.query.clone(),
            kind: self.kind,
            match_count: self.matches.len(),
            selected_number: self.current().map(|_| self.selected + 1),
            selected: self.selected_choice(),
            loaded_commits: self.report.commits.len(),
            next: self.report.next.clone().filter(|_| self.can_load_more()),
        }
    }

    pub fn can_load_more(&self) -> bool {
        self.kind.includes(RevisionKind::Commit) && self.report.next.is_some()
    }

    fn older(&mut self) -> eyre::Result<()> {
        ensure!(
            self.can_load_more(),
            "No older commits are available in this list."
        );
        let next = self
            .report
            .next
            .as_ref()
            .ok_or_eyre("Missing history cursor")?;
        let page = RepoInspectOperation::execute(
            Path::new(&self.report.repo_path),
            next.as_str(),
            RepoInspectOperation::PAGE_SIZE,
        )?;
        let current = self.current();
        let first = self.report.commits.len();
        self.report.commits.extend(page.commits);
        self.report.next = page.next;
        self.filter();
        let first_match = self
            .matches
            .iter()
            .position(|r| matches!(r, RevisionRow::Commit(i) if *i >= first));
        if let Some(index) =
            first_match.or_else(|| self.matches.iter().position(|&r| Some(r) == current))
        {
            self.select(index);
        }
        Ok(())
    }

    pub fn navigate(&mut self, action: Action) {
        let next = match action {
            Action::First => 0,
            Action::Last => self.matches.len(),
            Action::Next => self.selected.saturating_add(1),
            Action::PageDown => self.selected.saturating_add(self.rows_per_page),
            Action::PageUp => self.selected.saturating_sub(self.rows_per_page),
            Action::Previous => self.selected.saturating_sub(1),
            _ => self.selected,
        };
        self.select(next);
    }
}

#[derive(Debug, Clone)]
pub(super) struct RevisionPicker {
    pub page: RevisionPage,
    pub previous: Option<RevisionPage>,
    pub focus: bool,
}

impl RevisionPicker {
    pub fn new(report: RepoInspectReport) -> Self {
        Self {
            page: RevisionPage::new(report, "HEAD".into(), RevisionKind::All),
            previous: None,
            focus: true,
        }
    }

    fn focus_request(&mut self, request: RevisionPickerRequest) -> eyre::Result<()> {
        let kind = request.kind.unwrap_or(self.page.kind);
        ensure!(
            self.previous.is_none() || kind == RevisionKind::Commit,
            "Return from history before choosing another category."
        );
        if kind != self.page.kind || request.query.is_some() {
            self.page.kind = kind;
            if let Some(query) = request.query {
                self.page.query = query;
            }
            self.page.filter();
        }
        if let Some(value) = request.to {
            let index = self
                .page
                .matches
                .iter()
                .position(|&row| self.page.value(row) == value)
                .ok_or_eyre("Expected a full ref name or commit ID in the filtered list.")?;
            self.page.select(index);
        }
        Ok(())
    }

    fn history(&mut self) -> eyre::Result<()> {
        let Some(row @ RevisionRow::Reference(_)) = self.page.current() else {
            eyre::bail!("Choose a branch, remote or tag to browse its history.");
        };
        let from = self.page.value(row).to_owned();
        let report = RepoInspectOperation::execute(
            Path::new(&self.page.report.repo_path),
            &from,
            RepoInspectOperation::PAGE_SIZE,
        )?;
        let history = RevisionPage::new(report, from, RevisionKind::Commit);
        self.previous = Some(mem::replace(&mut self.page, history));
        Ok(())
    }
}

impl LauncherScreen {
    pub fn commit_form(&self) -> Option<Box<CommitFormSnapshot>> {
        (self.form.mode == LauncherMode::Commits).then(|| {
            Box::new(CommitFormSnapshot {
                repo: self.form.repo_path.clone(),
                base: self.form.base.clone(),
                head: self.form.head.clone(),
                base_commit: self.form.picked_commit(&self.form.base).cloned(),
                head_commit: self.form.picked_commit(&self.form.head).cloned(),
            })
        })
    }

    pub fn revision_snapshot(&self) -> Option<Box<RevisionPickerSnapshot>> {
        let (_, SelectionList::Revisions(picker)) = self.picker.as_ref()? else {
            return None;
        };
        Some(Box::new(picker.page.snapshot()))
    }

    pub fn revise(&mut self, request: RevisionPickerRequest) -> eyre::Result<()> {
        let Some((target, SelectionList::Revisions(picker))) = &mut self.picker else {
            eyre::bail!("Open the base or head revision picker with window launcher first.");
        };
        let target = *target;
        let action = request.action;
        picker.focus_request(request)?;
        picker.focus = true;
        match action {
            Action::Back => {
                if let Some(mut prev) = picker.previous.take() {
                    prev.reveal = true;
                    picker.page = prev;
                } else {
                    self.picker = None;
                }
            }
            Action::History => picker.history()?,
            Action::Older => picker.page.older()?,
            Action::Choose => {
                let choice = picker
                    .page
                    .selected_choice()
                    .ok_or_eyre("No revision matches this search.")?;
                self.accept(target, choice.value);
                if let Some(commit) = choice.commit
                    && self.form.mode == LauncherMode::Commits
                {
                    self.form.remember_commit(commit);
                }
            }
            Action::Single => {
                ensure!(
                    self.form.mode == LauncherMode::Commits,
                    "Choose commit mode to compare one commit."
                );
                ensure!(
                    self.form.merge_base.trim().is_empty() && self.form.pr_number.trim().is_empty(),
                    "Clear the PR number and merge base before comparing one commit."
                );
                let Some(row @ RevisionRow::Commit(i)) = picker.page.current() else {
                    eyre::bail!("Select a commit to compare it with its first parent.");
                };
                let parent = picker
                    .page
                    .first_parent(i)
                    .ok_or_eyre("This commit has no first parent in the local history.")?;
                self.form.base = parent.to_string();
                picker.page.value(row).clone_into(&mut self.form.head);
                self.form
                    .remember_commit(picker.page.report.commits[i].clone());
                self.picker = None;
            }
            _ => picker.page.navigate(action),
        }
        Ok(())
    }
}
