use super::ChangeVariant;
use crate::domain::ChangeDifference;
use crate::domain::ChangeOverlap;
use crate::domain::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ComparedPath {
    pub path: RepoRelativePath,
    pub overlap: ChangeOverlap,
    /// Populated for paths with multiple distinct changes.
    #[facet(default)]
    pub difference: Option<ChangeDifference>,
    pub variants: Vec<ChangeVariant>,
}

impl ComparedPath {
    pub(super) fn classify(variants: &[ChangeVariant]) -> Option<ChangeDifference> {
        let [first, rest @ ..] = variants else {
            return None;
        };
        if rest.is_empty() {
            return None;
        }
        // Include the old path for renames. Every head already shares
        // the destination path. No text decoding or tree reads are needed.
        let bases_agree = rest.iter().all(|v| {
            v.old_path == first.old_path
                && v.base_mode == first.base_mode
                && v.base_blob_id == first.base_blob_id
        });
        let heads_agree = rest
            .iter()
            .all(|v| v.head_mode == first.head_mode && v.head_blob_id == first.head_blob_id);
        Some(match (bases_agree, heads_agree) {
            (true, false) if first.base_mode.is_none() => ChangeDifference::New,
            (true, false) => ChangeDifference::Diverged,
            (false, true) if first.head_mode.is_none() => ChangeDifference::Removed,
            (false, true) => ChangeDifference::Converged,
            (false, false) => ChangeDifference::Both,
            (true, true) => ChangeDifference::Kind,
        })
    }
}
