use super::RefreshReceipt;
use super::StarRecord;
use super::StarTime;
use facet::Facet;

/// One account's current local rows and the refresh that produced them.
/// A filter applies only to rows. Counts in the receipt describe the commit.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
#[facet(deny_unknown_fields)]
pub struct StarList {
    pub refresh: RefreshReceipt,
    pub filtered_since: Option<StarTime>,
    pub records: Vec<StarRecord>,
}
