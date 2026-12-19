use super::MarkdownPosition;
use crate::domain::ClassSelection;
use crate::domain::DiffSettings;
use crate::domain::DiffSide;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::SourceTarget;
use eframe::egui::Vec2;

/// A return location in this pinned comparison. A diff row can point to
/// base-only text. Keep the scroll offset too, for the original context.
#[derive(Clone, Debug)]
pub(super) struct NavigationPoint {
    pub path: RepoRelativePath,
    pub mode: RenderMode,
    pub class: Option<ClassSelection>,
    pub row: Option<usize>,
    /// Survives a change in CRLF alignment that moves this row in the diff.
    pub target: Option<SourceTarget>,
    pub side: Option<DiffSide>,
    pub diff: DiffSettings,
    pub column: Option<usize>,
    pub offset: Option<Vec2>,
    pub size: Vec2,
    pub wrapped_target_visible: bool,
    pub wrapped_top: Option<(usize, f32)>,
    pub markdown: MarkdownPosition,
}
