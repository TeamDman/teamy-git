use super::SchemaHeader;
use super::StoreError;
use super::StoredDraft;
use crate::domain::BlobId;
use crate::domain::ComparisonIdentity;
use crate::domain::DraftId;
use crate::domain::GitObjectId;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewSource;
use crate::domain::Revision;
use crate::domain::SessionId;
use facet::Facet;
use std::collections::HashSet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(deny_unknown_fields)]
pub struct StoredSession {
    pub schema_version: u32,
    pub session_id: SessionId,
    pub revision: Revision,
    pub created_at: String,
    pub updated_at: String,
    pub source: ReviewSource,
    pub comparison: ComparisonIdentity,
    pub drafts: Vec<StoredDraft>,
    /// Sorted, unique paths belonging to this exact comparison.
    #[facet(default, skip_serializing_if = Vec::is_empty)]
    pub reviewed_files: Vec<RepoRelativePath>,
}

impl StoredSession {
    fn validate_comparison(c: &ComparisonIdentity) -> Result<(), StoreError> {
        for id in [&c.base, &c.merge_base, &c.head] {
            GitObjectId::parse(id.as_str()).map_err(StoreError::invalid)?;
        }
        Ok(())
    }

    /// # Errors
    /// Rejects invalid identities, duplicate drafts and empty anchors.
    pub fn validate(&self) -> Result<(), StoreError> {
        SchemaHeader::validate(self.schema_version, self.revision, &self.session_id)?;
        self.source.validate().map_err(StoreError::invalid)?;
        Self::validate_comparison(&self.comparison)?;
        if !self.reviewed_files.is_sorted_by(|a, b| a < b) {
            return Err(StoreError::invalid(
                "reviewed paths must be unique and sorted",
            ));
        }
        for path in &self.reviewed_files {
            RepoRelativePath::parse(path.as_str()).map_err(StoreError::invalid)?;
        }
        let mut ids = HashSet::new();
        for draft in &self.drafts {
            DraftId::parse(draft.draft_id.as_str()).map_err(StoreError::invalid)?;
            if !ids.insert(&draft.draft_id) {
                return Err(StoreError::invalid(format!(
                    "duplicate draft {}",
                    draft.draft_id
                )));
            }
            let anchor = &draft.anchor;
            anchor.source.validate().map_err(StoreError::invalid)?;
            Self::validate_comparison(&anchor.comparison)?;
            BlobId::parse(anchor.blob_id.as_str()).map_err(StoreError::invalid)?;
            for path in anchor.old_path.iter().chain([&anchor.path]) {
                RepoRelativePath::parse(path.as_str()).map_err(StoreError::invalid)?;
            }
            if anchor.byte_range.is_empty() {
                return Err(StoreError::invalid("empty draft anchor"));
            }
        }
        Ok(())
    }
}
