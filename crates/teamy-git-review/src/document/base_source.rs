use crate::domain::BlobId;
use std::fmt;

/// Original source bytes held while this document is open. When an exact
/// rename or a mode change shares the head blob, reuse its text.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct BaseSource {
    pub blob_id: BlobId,
    pub text: Option<String>,
}

impl fmt::Debug for BaseSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BaseSource")
            .field("blob_id", &self.blob_id)
            .finish_non_exhaustive()
    }
}
