use super::SchemaHeader;
use super::ScrollAnchor;
use super::StoreError;
use super::ViewSplitRatios;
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
    pub expanded_dirs: Vec<RepoRelativePath>,
    pub selected_file: Option<RepoRelativePath>,
    pub open_tabs: Vec<RepoRelativePath>,
    pub render_mode: RenderMode,
    pub scroll_anchor: Option<ScrollAnchor>,
    pub split_ratios: ViewSplitRatios,
}

impl StoredView {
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
        {
            RepoRelativePath::parse(path.as_str()).map_err(StoreError::invalid)?;
        }
        self.split_ratios.validate()
    }
}
