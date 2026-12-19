use crate::domain::DraftId;
use crate::domain::ReviewAnchor;
use crate::domain::Revision;
use crate::operations::DraftDetail;
use core::fmt;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

#[derive(Default)]
pub struct DraftEditorState {
    pub draft_id: Option<DraftId>,
    pub pending_anchor: Option<ReviewAnchor>,
    pub body: String,
    pub dirty: bool,
    pub revision: Option<u64>,
    pub(super) focus: bool,
    pub notice: Option<String>,
    pub is_conflict: bool,
}
impl fmt::Debug for DraftEditorState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DraftEditorState")
            .field("draft_id", &self.draft_id)
            .field("body", &"<redacted>")
            .field("dirty", &self.dirty)
            .field("is_conflict", &self.is_conflict)
            .finish_non_exhaustive()
    }
}
impl DraftEditorState {
    // Never reuse a revision after switching sessions within a window.
    fn next_revision() -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }

    pub(super) fn changed(&mut self) {
        self.dirty = true;
        self.revision = Some(Self::next_revision());
        if !self.is_conflict {
            self.notice = None;
        }
    }

    pub fn start_new(&mut self, anchor: ReviewAnchor) {
        if !self.dirty {
            *self = Self {
                pending_anchor: Some(anchor),
                revision: Some(Self::next_revision()),
                focus: true,
                ..Self::default()
            };
        }
    }
    pub fn load_existing(&mut self, detail: DraftDetail) {
        if !self.dirty {
            *self = Self {
                draft_id: Some(detail.draft_id),
                pending_anchor: Some(detail.anchor),
                body: detail.body,
                revision: Some(Self::next_revision()),
                ..Self::default()
            };
        }
    }
    pub fn mark_conflict(&mut self, expected: Revision, actual: Revision) {
        self.dirty = true;
        self.is_conflict = true;
        self.notice = Some(format!(
            "Your edit began at revision {expected}. The session is now at {actual}. Reloading discards your unsaved changes."
        ));
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
