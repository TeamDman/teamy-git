use super::ChoiceList;
use crate::domain::ChoiceAction as Action;
use crate::operations::RepoBrowseOperation;
use crate::operations::RepoBrowseReport;
use crate::operations::RepoListOperation;
use crate::window_ipc::ChoiceKind;
use crate::window_ipc::ChoiceRequest;
use crate::window_ipc::ChoiceSnapshot;
use crate::window_ipc::FolderLocation;
use crate::window_ipc::LauncherChoice;
use eyre::OptionExt;
use eyre::ensure;
use std::collections::VecDeque;
use std::mem;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Debug)]
struct Visit {
    folder: String,
    query: String,
    key: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct FolderPicker {
    pub report: Arc<RepoBrowseReport>,
    pub list: ChoiceList,
    pub location: String,
    history: VecDeque<Visit>,
}

/// A directory called `build.jar` is still a folder. Use the file type
/// reported by the listing, never the extension of a highlighted row.
pub(super) fn entry(report: &RepoBrowseReport, index: usize) -> (&str, ChoiceKind) {
    let jars = report.jars.as_deref().unwrap_or_default();
    if let Some(name) = jars.get(index) {
        return (name, ChoiceKind::Jar);
    }
    let folder = &report.folders[index - jars.len()];
    let kind = if folder.git_marker {
        ChoiceKind::Repository
    } else {
        ChoiceKind::Folder
    };
    (&folder.name, kind)
}

impl FolderPicker {
    pub fn load(path: &Path, jars: bool) -> eyre::Result<Self> {
        let report = RepoBrowseOperation::browse(path, jars)?;
        let mut list = ChoiceList::new(Self::count(&report));
        if let Some(names) = &report.jars
            && RepoBrowseOperation::is_jar(path)
            && path.is_file()
            && let Some(file) = path.file_name()
        {
            // A Windows path may use different casing. Never silently select
            // row one if the entered file is absent from the listing.
            let found =
                list.focus_match(|i| names.get(i).is_some_and(|name| file == name.as_str()));
            let alias = cfg!(windows)
                && !found
                && list.focus_match(|i| {
                    names
                        .get(i)
                        .is_some_and(|name| file.eq_ignore_ascii_case(name))
                });
            ensure!(
                found || alias,
                "No regular JAR named {} in this folder.",
                file.to_string_lossy()
            );
        }
        Ok(Self {
            list,
            location: report.path.clone(),
            report: Arc::new(report),
            history: VecDeque::new(),
        })
    }

    fn count(report: &RepoBrowseReport) -> usize {
        report.folders.len() + report.jars.as_ref().map_or(0, Vec::len)
    }

    pub fn filter(&mut self) {
        let report = &self.report;
        let matches = RepoListOperation::predicate(&self.list.query);
        self.list
            .filter((0..Self::count(report)).filter(|&i| matches(entry(report, i).0)));
    }

    pub fn matching_jars(&self) -> Option<usize> {
        let count = self.report.jars.as_ref()?.len();
        Some(self.list.indices.partition_point(|&i| i < count))
    }

    fn focus_name(&mut self, name: &str) -> bool {
        self.list.focus_match(|i| entry(&self.report, i).0 == name)
    }

    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty()
    }

    fn selected(&self) -> Option<LauncherChoice> {
        let (name, kind) = entry(&self.report, self.list.current()?);
        Some(LauncherChoice {
            key: name.to_owned(),
            value: Path::new(&self.report.path)
                .join(name)
                .display()
                .to_string(),
            kind,
        })
    }

    pub fn snapshot(&self) -> ChoiceSnapshot {
        ChoiceSnapshot {
            query: self.list.query.clone(),
            match_count: self.list.indices.len(),
            selected_number: self.list.number(),
            selected: self.selected(),
            pulls: None,
            location: Some(FolderLocation {
                path: self.report.path.clone(),
                parent: self.report.parent.clone(),
                drives: self.report.drives.clone(),
                git_marker: self.report.git_marker,
                can_go_back: self.can_go_back(),
            }),
        }
    }

    fn visit(&mut self, destination: &Path) -> eyre::Result<()> {
        let mut next = Self::load(destination, self.report.jars.is_some())?;
        if next.report.path != self.report.path {
            if self.history.len() == 32 {
                self.history.pop_front();
            }
            self.history.push_back(Visit {
                folder: self.report.path.clone(),
                query: self.list.query.clone(),
                key: self.selected().map(|item| item.key),
            });
        }
        next.history = mem::take(&mut self.history);
        *self = next;
        Ok(())
    }

    fn back(&mut self) -> eyre::Result<()> {
        let previous = self
            .history
            .back()
            .ok_or_eyre("No previous folder in this picker.")?;
        let mut next = Self::load(Path::new(&previous.folder), self.report.jars.is_some())?;
        next.list.query.clone_from(&previous.query);
        next.filter();
        if let Some(key) = &previous.key {
            next.focus_name(key);
        }
        self.history.pop_back();
        next.history = mem::take(&mut self.history);
        *self = next;
        Ok(())
    }

    fn up(&mut self) -> eyre::Result<()> {
        let old = Arc::clone(&self.report);
        let path = old
            .parent
            .as_deref()
            .ok_or_eyre("Already at the root folder.")?;
        self.visit(Path::new(path))?;
        if let Some(name) = Path::new(&old.path).file_name().and_then(|n| n.to_str()) {
            self.focus_name(name);
        }
        Ok(())
    }

    fn go(&mut self, path: &str) -> eyre::Result<()> {
        let input = RepoBrowseOperation::input_path(path);
        ensure!(!input.is_empty(), "Enter a folder path.");
        let path = Path::new(&self.report.path).join(input);
        if self.report.jars.is_some() && RepoBrowseOperation::is_jar(&path) && !path.is_dir() {
            ensure!(path.is_file(), "Cannot find the JAR at {}", path.display());
        }
        self.visit(&path)
    }

    pub fn apply(&mut self, request: ChoiceRequest) -> eyre::Result<Option<String>> {
        if let Some(path) = request.path {
            self.go(&path)?;
        }
        if let Some(query) = request.query {
            self.list.query = query;
            self.filter();
        }
        if let Some(key) = request.to {
            ensure!(
                self.focus_name(&key),
                "No visible entry named {key:?} in this folder."
            );
        }
        self.list.focus = true;
        let jars = self.report.jars.is_some();
        match request.action {
            Action::Back => self.back()?,
            Action::Up => self.up()?,
            Action::UseCurrent => {
                ensure!(!jars, "Choose a JAR file inside a directory.");
                ensure!(
                    self.location == self.report.path,
                    "Load the edited path with Go first."
                );
                return Ok(Some(self.report.path.clone()));
            }
            Action::Open | Action::Choose => {
                let selected = self
                    .selected()
                    .ok_or_eyre("No entry matches this filter.")?;
                if request.action == Action::Open && selected.kind != ChoiceKind::Jar {
                    self.visit(Path::new(&selected.value))?;
                } else {
                    ensure!(
                        !jars || selected.kind == ChoiceKind::Jar,
                        "Open this folder and choose a JAR inside it."
                    );
                    return Ok(Some(selected.value));
                }
            }
            step => self.list.navigate(step),
        }
        Ok(None)
    }
}
