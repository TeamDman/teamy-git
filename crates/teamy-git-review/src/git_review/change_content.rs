use super::LoadedBlobContent;
use crate::domain::ChangedFile;
use crate::domain::GitFileMode;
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

    pub fn base_anchorable(&self, file: &ChangedFile) -> bool {
        file.base_blob_id.is_some()
            && file.base_mode.is_some_and(GitFileMode::is_regular_file)
            && (self.shared_text(file)
                || (!self.base.contains(&0) && str::from_utf8(&self.base).is_ok()))
    }
}
