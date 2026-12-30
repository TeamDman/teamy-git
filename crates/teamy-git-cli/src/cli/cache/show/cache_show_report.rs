use facet::Facet;

/// Path report emitted by `teamy-git cache show`.
#[derive(Facet, Debug, Clone, PartialEq, Eq)]
pub struct CacheShowReport {
    /// Resolved disposable cache directory path.
    pub path: String,
}
