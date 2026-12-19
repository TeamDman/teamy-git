use crate::domain::GitObjectId;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct CommitSummary {
    pub id: GitObjectId,
    pub subject: String,
    pub author: String,
    pub committed_at: i64,
}
