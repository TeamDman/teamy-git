use crate::domain::DiffSettings;
use crate::domain::ExplorerAnchor;
use crate::domain::ExplorerLayout;
use crate::domain::ExplorerSort;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::store::ScrollAnchor;
use crate::store::StoredView;
use crate::store::ViewSplitRatios;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]
pub struct ViewShowReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub provenance: StateProvenance,
    pub view_id: ViewId,
    pub view_revision: Revision,
    pub explorer_visible: bool,
    #[facet(default)]
    pub drafts_visible: bool,
    #[facet(default)]
    pub explorer_layout: ExplorerLayout,
    #[facet(default)]
    pub explorer_sort: ExplorerSort,
    #[facet(default)]
    pub explorer_hover_preview: bool,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub explorer_anchor: Option<ExplorerAnchor>,
    pub expanded_dirs: Vec<RepoRelativePath>,
    pub selected_file: Option<RepoRelativePath>,
    pub open_tabs: Vec<RepoRelativePath>,
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub preview_tab: Option<RepoRelativePath>,
    pub render_mode: RenderMode,
    #[facet(default)]
    pub diff: DiffSettings,
    pub scroll_anchor: Option<ScrollAnchor>,
    pub split_ratios: ViewSplitRatios,
}

impl ViewShowReport {
    pub(super) fn saved(session_revision: Revision, view: StoredView) -> Self {
        Self {
            session_id: view.session_id,
            view_id: view.view_id,
            session_revision,
            view_revision: view.revision,
            provenance: StateProvenance::Saved,
            explorer_visible: view.explorer_visible,
            drafts_visible: view.drafts_visible,
            explorer_layout: view.explorer_layout,
            explorer_sort: view.explorer_sort,
            explorer_hover_preview: view.explorer_hover_preview,
            expanded_dirs: view.expanded_dirs,
            explorer_anchor: view.explorer_anchor,
            selected_file: view.selected_file,
            open_tabs: view.open_tabs,
            preview_tab: view.preview_tab,
            render_mode: view.render_mode,
            diff: view.diff,
            scroll_anchor: view.scroll_anchor,
            split_ratios: view.split_ratios,
        }
    }
}
