#[derive(Default)]
pub(super) struct BlobPair {
    pub base: Option<Vec<u8>>,
    pub head: Option<Vec<u8>>,
}
