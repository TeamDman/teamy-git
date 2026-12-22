use super::ReviewWindowState;
use super::SourceNavigator;
use crate::document::DocumentContentState;
use crate::document::FindHit;
use crate::document::FindPattern;
use crate::document::ReviewDocument;
use crate::domain::FindOptions;
use crate::operations::OperationError;
use crate::window_ipc::FindAction as Action;
use crate::window_ipc::FindSnapshot;

#[derive(Debug, Default)]
pub(super) struct FindBar {
    pub options: FindOptions,
    pub hits: Vec<FindHit>,
    pub current: usize,
    pub truncated: bool,
    pub focus: bool,
    pub scroll_to: Option<usize>,
    pub rendered: bool,
}

impl FindBar {
    const MAX_HITS: usize = 100_000;

    pub(super) fn search(
        doc: &ReviewDocument,
        options: FindOptions,
    ) -> Result<Self, OperationError> {
        let pattern = FindPattern::new(&options).map_err(|e| OperationError::InvalidInput {
            detail: e.to_string(),
        })?;
        let mut hits: Vec<_> = if let Some(diff) = &doc.source_diff {
            diff.lines
                .iter()
                .enumerate()
                .flat_map(|(i, line)| pattern.hits(i, &line.text))
                .take(Self::MAX_HITS + 1)
                .collect()
        } else if let DocumentContentState::Anchorable { blocks, .. } = &doc.state {
            blocks
                .iter()
                .enumerate()
                .flat_map(|(i, b)| pattern.hits(i, &b.text))
                .take(Self::MAX_HITS + 1)
                .collect()
        } else {
            return Err(Self::unreadable());
        };
        let truncated = hits.len() > Self::MAX_HITS;
        hits.truncate(Self::MAX_HITS);
        Ok(Self {
            options,
            hits,
            truncated,
            rendered: doc.source_diff.is_none(),
            ..Self::default()
        })
    }

    fn unreadable() -> OperationError {
        OperationError::InvalidInput {
            detail: "Open a readable text file to find text.".into(),
        }
    }

    pub fn snapshot(&self) -> FindSnapshot {
        let hit = self.hits.get(self.current);
        FindSnapshot {
            case_sensitive: self.options.case_sensitive,
            whole_word: self.options.whole_word,
            match_count: self.hits.len(),
            selected_number: hit.map(|_| self.current + 1),
            truncated: self.truncated,
            block: hit.filter(|_| self.rendered).map(|h| h.row + 1),
            column: hit.map(|h| h.column),
        }
    }
}

impl ReviewWindowState {
    pub(super) fn find(&mut self, action: Action) -> Result<(), OperationError> {
        match action {
            Action::Toggle => {
                return self.find(if self.find_bar.is_some() {
                    Action::Dismiss
                } else {
                    Action::Prompt
                });
            }
            Action::Dismiss => {
                self.find_bar = None;
                return Ok(());
            }
            Action::Prompt => {
                let doc = self.document.as_ref().ok_or_else(FindBar::unreadable)?;
                if doc.source_diff.is_none()
                    && !matches!(doc.state, DocumentContentState::Anchorable { .. })
                {
                    return Err(FindBar::unreadable());
                }
                let bar = self.find_bar.get_or_insert_with(FindBar::default);
                if let Some(text) = self
                    .active_selection
                    .as_ref()
                    .map(|a| a.rendered_quote.as_str())
                    .filter(|t| {
                        !t.is_empty()
                            && t.len() <= FindPattern::LIMIT
                            && !t.contains(['\r', '\n', '\0'])
                    })
                {
                    let mut options = bar.options.clone();
                    text.clone_into(&mut options.text);
                    *bar = FindBar::search(doc, options)?;
                }
                bar.rendered = doc.source_diff.is_none();
                bar.focus = true;
                return Ok(());
            }
            Action::Search(options) => {
                let doc = self.document.as_ref().ok_or_else(FindBar::unreadable)?;
                self.find_bar = Some(FindBar::search(doc, options)?);
            }
            Action::Next | Action::Previous | Action::Pick(_) => {
                let bar = self
                    .find_bar
                    .as_mut()
                    .filter(|f| !f.hits.is_empty())
                    .ok_or_else(|| OperationError::InvalidInput {
                        detail: "Find text with at least one match first.".into(),
                    })?;
                let count = bar.hits.len();
                bar.current = match action {
                    Action::Next => (bar.current + 1) % count,
                    Action::Previous => (bar.current + count - 1) % count,
                    Action::Pick(number) if (1..=count).contains(&number) => number - 1,
                    _ => {
                        return Err(OperationError::InvalidInput {
                            detail: format!("Choose a match number from 1 to {count}."),
                        });
                    }
                };
            }
        }
        if let Some(bar) = &mut self.find_bar
            && let Some(hit) = bar.hits.get(bar.current)
        {
            self.active_selection = None;
            self.selection_error = None;
            if bar.rendered {
                bar.scroll_to = Some(hit.row);
            } else {
                self.source_rows.reveal(hit.row);
                self.navigator = SourceNavigator::at(Some(hit.row), Some(hit.column), None);
                self.follow_source_position();
            }
        }
        Ok(())
    }
}
