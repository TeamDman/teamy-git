use super::LoadedBlobContent;
use crate::domain::ChangedFile;
use crate::domain::FileChangeKind;
use crate::domain::GitFileMode;
use crate::domain::TextEquivalence;
use std::str;

pub(crate) struct ChangeContent {
    pub base: Vec<u8>,
    pub head: LoadedBlobContent,
}

impl ChangeContent {
    pub fn shared_text(&self, file: &ChangedFile) -> bool {
        file.base_blob_id == file.head_blob_id
            && matches!(self.head, LoadedBlobContent::Utf8Text { .. })
    }

    pub fn equivalence(&self, file: &ChangedFile) -> Option<TextEquivalence> {
        if file.change_kind != FileChangeKind::Modified
            || file.old_path.is_some()
            || file.base_mode != file.head_mode
            || !file.base_mode.is_some_and(GitFileMode::is_regular_file)
            || self.base.contains(&0)
        {
            return None;
        }
        let LoadedBlobContent::Utf8Text { text, .. } = &self.head else {
            return None;
        };
        let java = file
            .path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("java"));
        TextEquivalence::compare(str::from_utf8(&self.base).ok()?, text, java)
    }

    pub fn base_anchorable(&self, file: &ChangedFile) -> bool {
        file.base_blob_id.is_some()
            && file.base_mode.is_some_and(GitFileMode::is_regular_file)
            && (self.shared_text(file)
                || (!self.base.contains(&0) && str::from_utf8(&self.base).is_ok()))
    }
}
