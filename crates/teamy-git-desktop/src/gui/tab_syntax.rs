use crate::document::ReviewDocument;
use crate::domain::BlobId;
use crate::domain::DiffSide;
use crate::domain::EolMode;
use crate::domain::RepoRelativePath;
use crate::domain::SyntaxSpan;
use crate::operations::ChangedFileReport;
use crate::operations::OperationError;
use crate::operations::ViewShowReport;
use std::collections::VecDeque;
use std::mem;
use tracing::Span;

/// Only inactive, still-open tabs in the current pinned comparison. Reload
/// text from the reader every time, including when an object has disappeared.
#[derive(Debug, Default)]
pub(super) struct TabSyntax {
    recent: VecDeque<Entry>,
}

const MAX_TABS: usize = 8;
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug)]
struct Entry {
    path: RepoRelativePath,
    old_path: Option<RepoRelativePath>,
    base: Option<BlobId>,
    head: Option<BlobId>,
    eol: EolMode,
    rows: Vec<Vec<SyntaxSpan>>,
    bytes: usize,
}

impl Entry {
    fn matches(&self, file: &ChangedFileReport, eol: EolMode) -> bool {
        self.path == file.path
            && self.old_path == file.old_path
            && self.base == file.base_blob_id
            && self.head == file.head_blob_id
            && self.eol == eol
    }

    fn restore(self, doc: &mut ReviewDocument) -> bool {
        if self.base.as_ref() != doc.blob_for(DiffSide::Base)
            || self.head != doc.blob_id
            || self.path != doc.path
            || self.old_path != doc.old_path
        {
            return false;
        }
        let Some(diff) = &mut doc.source_diff else {
            return false;
        };
        // Validate the complete row mapping before applying any colors.
        if diff.lines.len() != self.rows.len()
            || diff.lines.iter().zip(&self.rows).any(|(line, spans)| {
                spans
                    .iter()
                    .any(|span| line.text.get(span.bytes.start..span.bytes.end).is_none())
            })
        {
            return false;
        }
        for (line, syntax) in diff.lines.iter_mut().zip(self.rows) {
            line.syntax = syntax;
        }
        true
    }
}

impl TabSyntax {
    pub(super) fn read(
        &mut self,
        file: &ChangedFileReport,
        eol: EolMode,
        read: impl Fn(bool) -> Result<ReviewDocument, OperationError>,
    ) -> Result<ReviewDocument, OperationError> {
        let Some(entry) = self
            .recent
            .iter()
            .position(|item| item.matches(file, eol))
            .and_then(|index| self.recent.remove(index))
        else {
            return read(true);
        };
        let mut doc = read(false)?;
        if doc.source_diff.is_none() {
            return Ok(doc);
        }
        if !entry.restore(&mut doc) {
            return read(true);
        }
        Span::current().record("reused_syntax", true);
        Ok(doc)
    }

    pub(super) fn retain(&mut self, view: &ViewShowReport) {
        self.recent
            .retain(|entry| entry.eol == view.diff.eol && view.open_tabs.contains(&entry.path));
    }

    /// Called only as a document is replaced. Move token vectors out of it.
    pub(super) fn park(&mut self, doc: &mut ReviewDocument, eol: EolMode, view: &ViewShowReport) {
        if doc.class.is_some()
            || doc.jar.is_some()
            || eol != view.diff.eol
            || !view.open_tabs.contains(&doc.path)
        {
            return;
        }
        let base = doc.blob_for(DiffSide::Base).cloned();
        let Some(diff) = &mut doc.source_diff else {
            return;
        };
        if diff.lines.iter().all(|line| line.syntax.is_empty()) {
            return;
        }
        let bytes = size_of::<Entry>()
            + doc.path.as_str().len()
            + doc.old_path.as_ref().map_or(0, |path| path.as_str().len())
            + base.as_ref().map_or(0, |id| id.as_str().len())
            + doc.blob_id.as_ref().map_or(0, |id| id.as_str().len())
            + diff.lines.len() * size_of::<Vec<SyntaxSpan>>()
            + diff
                .lines
                .iter()
                .map(|line| line.syntax.capacity() * size_of::<SyntaxSpan>())
                .sum::<usize>();
        if bytes > MAX_BYTES {
            return;
        }
        self.recent.retain(|item| item.path != doc.path);
        let mut total = bytes + self.recent.iter().map(|item| item.bytes).sum::<usize>();
        while self.recent.len() >= MAX_TABS || total > MAX_BYTES {
            let Some(oldest) = self.recent.pop_front() else {
                break;
            };
            total -= oldest.bytes;
        }
        self.recent.push_back(Entry {
            path: doc.path.clone(),
            old_path: doc.old_path.clone(),
            base,
            head: doc.blob_id.clone(),
            eol,
            rows: diff
                .lines
                .iter_mut()
                .map(|line| mem::take(&mut line.syntax))
                .collect(),
            bytes,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::DiffUpdate;
    use crate::domain::TabAction;
    use crate::gui::ReviewWindowState;
    use crate::gui::test_review::source_change;
    use tempfile::TempDir;

    fn fixture() -> (TempDir, ReviewWindowState) {
        source_change(
            Some("class First { int count = 1; }\r\n"),
            "class First { int count = 2; String name = \"🍒\"; }\n",
            ["a.java", "b.java"],
        )
    }

    #[test]
    fn returning_moves_only_colors_and_obeys_close_and_eol_changes() {
        let (_dir, mut state) = fixture();
        let initial = state.document.clone().unwrap();
        let other = state.files[1].path.clone();
        state.select_file(other.clone(), None).unwrap();
        let entry = &state.tab_syntax.recent[0];
        assert_eq!(entry.path, initial.path);
        assert!(entry.rows.iter().all(|row| !row.is_empty()));
        state
            .tab(TabAction::Previous, state.view.view_revision)
            .unwrap();
        assert_eq!(state.document.as_ref(), Some(&initial));
        assert_eq!(state.tab_syntax.recent.len(), 1);
        assert_eq!(state.tab_syntax.recent[0].path, other);
        state
            .tab(
                TabAction::Close(Some(other.clone())),
                state.view.view_revision,
            )
            .unwrap();
        assert!(state.tab_syntax.recent.is_empty());
        state.select_file(other, None).unwrap();
        assert_eq!(state.tab_syntax.recent.len(), 1);
        state
            .set_diff(
                DiffUpdate {
                    eol: Some(EolMode::IgnoreCrlf),
                    ..DiffUpdate::default()
                },
                state.view.view_revision,
            )
            .unwrap();
        assert!(state.tab_syntax.recent.is_empty());
        state
            .tab(TabAction::CloseAll, state.view.view_revision)
            .unwrap();
        assert!(state.tab_syntax.recent.is_empty());
    }

    #[test]
    fn a_hit_never_masks_reader_errors_or_applies_invalid_ranges() {
        let (_dir, state) = fixture();
        let doc = state.document.as_ref().unwrap();
        let file = state.current_file().unwrap();
        let mut tabs = TabSyntax::default();
        let eol = state.view.diff.eol;
        tabs.park(&mut doc.clone(), eol, &state.view);
        let error = tabs
            .read(file, eol, |syntax| {
                assert!(!syntax);
                Err(OperationError::InvalidInput {
                    detail: "missing object".into(),
                })
            })
            .unwrap_err();
        assert!(error.to_string().contains("missing object"));
        let mut blank = doc.clone();
        tabs.park(&mut blank, eol, &state.view);
        let restored = tabs
            .read(file, eol, |syntax| {
                assert!(!syntax);
                Ok(blank.clone())
            })
            .unwrap();
        assert_eq!(restored, *doc);
        tabs.park(&mut doc.clone(), eol, &state.view);
        tabs.recent[0].rows[1][0].bytes.end = usize::MAX;
        let restored = tabs
            .read(file, eol, |syntax| {
                Ok(if syntax { doc.clone() } else { blank.clone() })
            })
            .unwrap();
        assert_eq!(restored, *doc);
    }

    #[test]
    fn replaces_oldest_colors_and_checks_pins_and_paths() {
        let (_dir, state) = fixture();
        let mut tabs = TabSyntax::default();
        let mut view = state.view.clone();
        let doc = state.document.as_ref().unwrap();
        let eol = view.diff.eol;
        let mut file = state.current_file().unwrap().clone();
        tabs.park(&mut doc.clone(), eol, &view);
        let saved = &tabs.recent[0];
        assert!(saved.matches(&file, eol));
        assert!(!saved.matches(&file, EolMode::IgnoreCrlf));
        file.old_path = Some(file.path.clone());
        assert!(!saved.matches(&file, eol));
        file.old_path = None;
        file.base_blob_id = None;
        assert!(!saved.matches(&file, eol));
        for i in 0..MAX_TABS {
            let mut other = doc.clone();
            other.path = RepoRelativePath::parse(format!("copy{i}.java")).unwrap();
            view.open_tabs.push(other.path.clone());
            tabs.park(&mut other, eol, &view);
        }
        assert_eq!(tabs.recent.len(), MAX_TABS);
        assert_eq!(tabs.recent[0].path.as_str(), "copy0.java");
        tabs.recent.truncate(2);
        tabs.recent[0].bytes = MAX_BYTES - tabs.recent[1].bytes;
        tabs.park(&mut doc.clone(), eol, &view);
        assert_eq!(tabs.recent[0].path.as_str(), "copy1.java");
        assert_eq!(tabs.recent.len(), 2);
    }
}
