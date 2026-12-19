use crate::domain::Revision;
use facet::Facet;

/// The Markdown itself can contain private comments and source text.
/// Only expose counts and options on the live window channel.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ExportSnapshot {
    pub session_revision: Revision,
    pub draft_count: usize,
    pub stale_count: usize,
    pub exported_count: usize,
    pub include_quotes: bool,
    pub include_stale: bool,
    pub copy_requested: bool,
}
