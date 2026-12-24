use super::ReviewLabel;
use crate::operations::SessionListEntry;
use facet::Facet;

/// Flattened, Facet-reflected table row for the `Reviews` inventory view.
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub(super) struct TeamyGitReviewRow {
    pub session_id: String,
    pub title: String,
    pub detail: String,
    pub kind: String,
    pub repository: String,
    pub status: String,
    pub reviewed_count: usize,
    pub draft_count: usize,
    pub comparison: String,
    pub updated_at: String,
    pub archived: bool,
}

impl TeamyGitReviewRow {
    pub(super) fn from_entry(entry: &SessionListEntry, archived: bool) -> Self {
        let label = ReviewLabel::new(&entry.session_id, &entry.source);
        let kind = if entry.source.jars.is_some() {
            "JARs"
        } else if entry.source.folders.is_some() {
            "Folders"
        } else if entry.source.pr_number.is_some() {
            "GitHub PR"
        } else {
            "Commits"
        };
        let repository = if entry.source.jars.is_some() || entry.source.folders.is_some() {
            label.title.clone()
        } else {
            entry.source.repository_name()
        };
        let base_short: String = entry
            .comparison
            .merge_base
            .as_str()
            .chars()
            .take(7)
            .collect();
        let head_short: String = entry.comparison.head.as_str().chars().take(7).collect();
        Self {
            session_id: entry.session_id.as_str().to_owned(),
            title: label.title,
            detail: label.detail,
            kind: kind.to_owned(),
            repository,
            status: if archived {
                "Archived".to_owned()
            } else {
                "Active".to_owned()
            },
            reviewed_count: entry.reviewed_count,
            draft_count: entry.draft_count,
            comparison: format!("{base_short} → {head_short}"),
            updated_at: entry.updated_at.clone(),
            archived,
        }
    }
}
