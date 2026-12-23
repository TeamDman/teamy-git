use super::SchemaHeader;
use super::ScrollAnchor;
use super::StoreError;
use super::ViewSplitRatios;
use crate::domain::DiffSettings;
use crate::domain::ExplorerAnchor;
use crate::domain::ExplorerLayout;
use crate::domain::ExplorerSort;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]
#[facet(deny_unknown_fields)]
pub struct StoredView {
    pub schema_version: u32,
    pub session_id: SessionId,
    pub view_id: ViewId,
    pub revision: Revision,
    pub updated_at: String,
    pub explorer_visible: bool,
    #[facet(default)]
    pub drafts_visible: bool,
    #[facet(default, skip_serializing_if = ExplorerLayout::is_list)]
    pub explorer_layout: ExplorerLayout,
    #[facet(default, skip_serializing_if = ExplorerSort::is_name)]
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
    #[facet(default,skip_serializing_if=DiffSettings::is_default)]
    pub diff: DiffSettings,
    pub scroll_anchor: Option<ScrollAnchor>,
    pub split_ratios: ViewSplitRatios,
}

impl StoredView {
    pub(crate) fn reveal_selection(&mut self) {
        self.explorer_anchor = None;
        if let Some(path) = &self.selected_file {
            self.expanded_dirs.extend(path.parent_dirs());
            self.expanded_dirs.sort();
            self.expanded_dirs.dedup();
        }
    }

    /// # Errors
    /// Rejects invalid view identities, paths and panel sizes.
    pub fn validate(&self) -> Result<(), StoreError> {
        SchemaHeader::validate(self.schema_version, self.revision, &self.session_id)?;
        ViewId::parse(self.view_id.as_str()).map_err(StoreError::invalid)?;
        for path in self
            .expanded_dirs
            .iter()
            .chain(&self.open_tabs)
            .chain(&self.selected_file)
            .chain(self.explorer_anchor.iter().map(|anchor| &anchor.path))
        {
            RepoRelativePath::parse(path.as_str()).map_err(StoreError::invalid)?;
        }
        if self
            .preview_tab
            .as_ref()
            .is_some_and(|path| !self.open_tabs.contains(path))
        {
            return Err(StoreError::Validation {
                detail: "preview must name an open tab".into(),
            });
        }
        self.split_ratios.validate()
    }
}
