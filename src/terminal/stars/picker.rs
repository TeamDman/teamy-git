use super::clean;
use crossterm::event::KeyCode;
use crossterm::event::KeyEvent;
use crossterm::event::KeyEventKind;
use crossterm::event::KeyModifiers;
use nucleo::Config;
use nucleo::Nucleo;
use nucleo::pattern::CaseMatching;
use nucleo::pattern::Normalization;
use std::sync::Arc;
use teamy_git_github::stars::StarRecord;

const MAX_QUERY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    None,
    Close,
    Accept,
    Refresh,
}

pub(super) struct Picker {
    matcher: Nucleo<StarRecord>,
    pub query: String,
    pub selected: u32,
    pub rows: usize,
    pub matching: bool,
    preferred: Option<u64>,
    // Typing and pressing Enter can arrive in one terminal read. Never use
    // the preceding query's snapshot, or silently discard that Enter.
    accept_when_ready: bool,
}

impl Picker {
    pub fn new() -> Self {
        Self {
            matcher: Nucleo::new(Config::DEFAULT, Arc::new(|| {}), Some(1), 1),
            query: String::new(),
            selected: 0,
            rows: 0,
            matching: false,
            preferred: None,
            accept_when_ready: false,
        }
    }

    pub fn replace(&mut self, records: Vec<StarRecord>) {
        self.preferred = self.preferred.or_else(|| self.current().map(|r| r.id));
        // Keep a valid previous snapshot until the first update. An empty
        // replacement (including a rejected preview) must clear immediately.
        self.matcher.restart(records.is_empty());
        self.rows = records.len();
        self.selected = 0;
        let injector = self.matcher.injector();
        for record in records {
            injector.push(record, |row, columns| {
                let text = format!(
                    "{} {} {} {}",
                    row.full_name,
                    row.language.as_deref().unwrap_or_default(),
                    row.topics.join(" "),
                    row.description.as_deref().unwrap_or_default()
                );
                columns[0] = clean(&text).into();
            });
        }
        self.reparse();
        self.tick();
    }

    pub fn pending(&self) -> bool {
        self.matching || self.accept_when_ready
    }

    fn reparse(&mut self) {
        self.matcher.pattern.reparse(
            0,
            &self.query,
            CaseMatching::Smart,
            Normalization::Smart,
            false,
        );
        self.matching = true;
    }

    pub fn tick(&mut self) -> bool {
        if !self.matching {
            return false;
        }
        let status = self.matcher.tick(2);
        self.matching = status.running;
        if status.changed || !self.matching {
            if let Some(id) = self.preferred {
                if let Some(index) = self
                    .matcher
                    .snapshot()
                    .matched_items(..)
                    .position(|item| item.data.id == id)
                {
                    self.selected = u32::try_from(index).unwrap_or_default();
                }
                if !self.matching {
                    self.preferred = None;
                }
            }
            self.selected = self.selected.min(self.count().saturating_sub(1));
            return true;
        }
        false
    }

    pub fn count(&self) -> u32 {
        self.matcher.snapshot().matched_item_count()
    }

    pub fn at(&self, index: u32) -> Option<&StarRecord> {
        self.matcher
            .snapshot()
            .get_matched_item(index)
            .map(|item| item.data)
    }

    pub fn current(&self) -> Option<&StarRecord> {
        self.at(self.selected)
    }

    /// Called after tick so an acceptance always uses the latest query.
    pub fn resolve(&mut self, action: Action) -> Action {
        match action {
            Action::Accept => self.accept_when_ready = true,
            Action::None => {}
            Action::Refresh | Action::Close => {
                self.accept_when_ready = false;
                return action;
            }
        }
        if self.accept_when_ready && !self.matching {
            self.accept_when_ready = false;
            if self.current().is_some() {
                return Action::Accept;
            }
        }
        Action::None
    }

    fn move_selection(&mut self, index: u32) {
        self.accept_when_ready = false;
        self.preferred = None;
        self.selected = index.min(self.count().saturating_sub(1));
    }

    fn changed_query(&mut self) {
        self.move_selection(0);
        self.reparse();
    }

    pub fn insert(&mut self, text: &str) {
        let available = MAX_QUERY.saturating_sub(self.query.chars().count());
        if available == 0 || text.is_empty() {
            return;
        }
        self.query.extend(clean(text).chars().take(available));
        self.changed_query();
    }

    pub fn key(&mut self, key: KeyEvent, step: u32) -> Action {
        if key.kind == KeyEventKind::Release {
            return Action::None;
        }
        // Windows reports AltGr as Ctrl+Alt with a translated printable
        // character. It must never trigger a Ctrl-only action.
        let alt_gr = cfg!(windows)
            && key
                .modifiers
                .contains(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key
                .modifiers
                .intersects(KeyModifiers::ALT | KeyModifiers::SUPER);
        match key.code {
            KeyCode::Esc => return Action::Close,
            KeyCode::Char('c' | 'C') if ctrl => return Action::Close,
            KeyCode::Char('r' | 'R') if ctrl && key.kind == KeyEventKind::Press => {
                return Action::Refresh;
            }
            KeyCode::Char('u' | 'U') if ctrl => {
                if !self.query.is_empty() {
                    self.query.clear();
                    self.changed_query();
                }
            }
            KeyCode::Enter if key.kind == KeyEventKind::Press => return Action::Accept,
            KeyCode::Up => self.move_selection(self.selected.saturating_sub(1)),
            KeyCode::Down => self.move_selection(self.selected.saturating_add(1)),
            KeyCode::PageUp => self.move_selection(self.selected.saturating_sub(step)),
            KeyCode::PageDown => self.move_selection(self.selected.saturating_add(step)),
            KeyCode::Home => self.move_selection(0),
            KeyCode::End => self.move_selection(u32::MAX),
            KeyCode::Backspace => {
                if self.query.pop().is_some() {
                    self.changed_query();
                }
            }
            KeyCode::Char(c)
                if (alt_gr
                    || !key.modifiers.intersects(
                        KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                    ))
                    && !c.is_control() =>
            {
                self.insert(&c.to_string());
            }
            _ => {}
        }
        Action::None
    }
}
