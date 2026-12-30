use super::hotkey_capture::HotkeyCapture;
use super::hotkey_search_recorder::HotkeySearchRecorder;
use eframe::egui::Context;
use eframe::egui::Id;
use eframe::egui::Memory;
use eframe::egui::Modifiers;
use eframe::egui::Ui;
use std::sync::Arc;
use std::time::Duration;
use std::time::Instant;
use teamy_git_review::hotkeys::ActionId;
use teamy_git_review::hotkeys::ChordDispatcher;
use teamy_git_review::hotkeys::HotkeyContext;
use teamy_git_review::hotkeys::HotkeyEdit;
use teamy_git_review::hotkeys::HotkeyRegistry;
use teamy_git_review::hotkeys::HotkeySnapshot;
use teamy_git_review::hotkeys::HotkeySource;
use teamy_git_review::hotkeys::HotkeyStore;
use teamy_git_review::hotkeys::KeySequence;
use teamy_git_review::hotkeys::ReviewAction;
use teamy_git_review::paths::AppHome;

const SAMPLE: Duration = Duration::from_millis(400);
const SETTLE: Duration = Duration::from_millis(120);

#[derive(Debug)]
pub(super) struct Hotkeys {
    pub store: HotkeyStore,
    pub current: HotkeySnapshot,
    pub error: Option<String>,
    pub message: Option<String>,
    pub selected: Option<(ActionId, Option<KeySequence>)>,
    pub capture: Option<HotkeyCapture>,
    pub search_recorder: HotkeySearchRecorder,
    pub confirm_reset: Option<String>,
    pub shell_enabled: bool,
    pub dispatcher: ChordDispatcher,
    pub awaiting_x: Option<(HotkeyContext, bool)>,
    pub previous_modifiers: Modifiers,
    candidate: Option<HotkeySource>,
    rejected: Option<HotkeySource>,
    next_read: Instant,
}

impl Hotkeys {
    pub fn new(home: &AppHome, ctx: &Context) -> Self {
        let mut this = Self {
            store: HotkeyStore::new(home),
            current: HotkeySnapshot::default(),
            error: None,
            message: None,
            selected: None,
            capture: None,
            search_recorder: HotkeySearchRecorder::default(),
            confirm_reset: None,
            shell_enabled: true,
            dispatcher: ChordDispatcher::default(),
            awaiting_x: None,
            previous_modifiers: Modifiers::NONE,
            candidate: None,
            rejected: None,
            next_read: Instant::now() + SAMPLE,
        };
        this.refresh(ctx);
        this
    }

    pub const fn editing(&self) -> bool {
        self.capture.is_some() || self.confirm_reset.is_some()
    }

    pub const fn recording_search(&self) -> bool {
        self.search_recorder.is_recording()
    }

    pub const fn shortcuts_suspended(&self) -> bool {
        self.editing() || self.recording_search()
    }

    pub const fn has_pending_chord(&self) -> bool {
        self.dispatcher.is_pending()
    }

    pub fn chord_status(&self, now: Instant) -> Option<String> {
        self.dispatcher.status_message(now)
    }

    pub fn start_capture(&mut self, action: ActionId, original: Option<KeySequence>) {
        self.search_recorder.stop();
        self.dispatcher.cancel();
        self.capture = Some(HotkeyCapture::new(
            action,
            original,
            self.current.source.revision(),
        ));
        self.message = None;
    }

    pub fn start_search_recording(&mut self, ctx: &Context) {
        self.dispatcher.cancel();
        ctx.memory_mut(|memory| {
            if let Some(focused) = memory.focused() {
                memory.surrender_focus(focused);
            }
        });
        self.search_recorder.start();
    }

    pub fn stop_search_recording(&mut self) {
        self.search_recorder.stop();
    }

    fn install(&mut self, ctx: &Context, snapshot: HotkeySnapshot) {
        self.current = snapshot;
        self.dispatcher.cancel();
        self.awaiting_x = None;
        self.candidate = None;
        self.rejected = None;
        self.error = None;
        self.message = None;
        if let Some((id, key)) = &mut self.selected {
            let keys = self.current.registry.keys(*id);
            if !key.is_some_and(|k| keys.contains(&k)) {
                *key = keys.first().copied();
            }
        }
        self.publish(ctx);
    }

    fn publish(&self, ctx: &Context) {
        let registry = Arc::clone(&self.current.registry);
        ctx.data_mut(|data| data.insert_temp(registry_id(), registry));
        ctx.request_repaint();
    }

    pub fn refresh(&mut self, ctx: &Context) {
        self.candidate = None;
        self.rejected = None;
        match self.store.load() {
            Ok(snapshot) => self.install(ctx, snapshot),
            Err(error) => {
                self.error = Some(error.to_string());
                self.publish(ctx);
            }
        }
    }

    pub fn poll(&mut self, ctx: &Context, now: Instant) {
        if self.dispatcher.expire_if_needed(now) {
            ctx.request_repaint();
        }
        if now >= self.next_read {
            self.next_read = now + SAMPLE;
            match self.store.read() {
                Err(error) => {
                    self.candidate = None;
                    self.error = Some(error.to_string());
                }
                Ok(source) if source == self.current.source => {
                    self.candidate = None;
                    self.rejected = None;
                    self.error = None;
                }
                Ok(source) if self.rejected.as_ref() == Some(&source) => self.candidate = None,
                Ok(source) if self.candidate.as_ref() == Some(&source) => {
                    self.candidate = None;
                    match source.parse() {
                        Ok(snapshot) => self.install(ctx, snapshot),
                        Err(error) => {
                            self.rejected = Some(source);
                            self.error = Some(error.to_string());
                        }
                    }
                }
                Ok(source) => {
                    self.candidate = Some(source);
                    self.next_read = now + SETTLE;
                }
            }
        }
        let mut wake = self.next_read.saturating_duration_since(now);
        if let Some(chord_wait) = self.dispatcher.remaining_timeout(now) {
            wake = wake.min(chord_wait);
        }
        ctx.request_repaint_after(wake);
    }

    pub fn apply(&mut self, ctx: &Context, edit: HotkeyEdit, revision: &str) -> bool {
        match self.store.apply(edit, Some(revision)) {
            Ok(snapshot) => {
                self.install(ctx, snapshot);
                self.message = Some("Saved keyboard shortcuts".into());
                true
            }
            Err(error) => {
                self.message = Some(error.to_string());
                false
            }
        }
    }
}

// Read-only text editors provide selection and caret navigation. An actual
// editable text field always wins over application and shell shortcuts.
pub(super) fn observe_read_only(ui: &Ui, id: Id) {
    ui.data_mut(|data| data.insert_temp(Id::new("review-read-only-focus"), id));
}

pub(super) fn typing(ctx: &Context) -> bool {
    ctx.text_edit_focused()
        && ctx.memory(Memory::focused)
            != ctx.data(|data| data.get_temp::<Id>(Id::new("review-read-only-focus")))
}

fn registry_id() -> Id {
    Id::new("teamy-git-effective-hotkeys")
}

pub(super) fn registry(ctx: &Context) -> Arc<HotkeyRegistry> {
    ctx.data(|data| data.get_temp::<Arc<HotkeyRegistry>>(registry_id()))
        .unwrap_or_default()
}

pub(super) fn hint(ui: &Ui, action: ReviewAction, label: &str) -> String {
    action_hint(ui, ActionId::Reader(action), label)
}

pub(super) fn action_hint(ui: &Ui, action: ActionId, label: &str) -> String {
    let shortcut = registry(ui.ctx()).shortcut(action);
    if shortcut.is_empty() {
        label.to_owned()
    } else {
        format!("{label}   {shortcut}")
    }
}
