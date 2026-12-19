use super::LoadedBlobContent;

pub(crate) struct ChangeContent {
    pub base: Vec<u8>,
    pub head: LoadedBlobContent,
}
