//! A scan owns these disposable representation validators. No global cache,
//! credential-derived identity, filesystem key or cross-refresh reads.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Identity {
    pub url: String,
    pub media_type: &'static str,
    pub auth_partition: &'static str,
}

#[derive(Debug)]
pub(super) struct Artifact<T> {
    pub identity: Identity,
    pub etag: Option<String>,
    pub value: T,
}

impl<T> Artifact<T> {
    pub fn validator(&self, key: &Identity) -> Option<&str> {
        (key == &self.identity)
            .then_some(self.etag.as_deref())
            .flatten()
    }
}
