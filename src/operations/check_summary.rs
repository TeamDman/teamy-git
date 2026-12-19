use facet::Facet;
use teamy_git_checks::ReviewTopic;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct CheckSummary {
    pub topic: ReviewTopic,
    pub count: usize,
    pub question: String,
}
