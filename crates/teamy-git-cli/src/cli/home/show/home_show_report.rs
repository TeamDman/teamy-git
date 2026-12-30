use facet::Facet;

/// Path report emitted by `teamy-git home show`.
#[derive(Facet, Debug, Clone, PartialEq, Eq)]
pub struct HomeShowReport {
    /// Resolved application home directory path.
    pub path: String,
}
