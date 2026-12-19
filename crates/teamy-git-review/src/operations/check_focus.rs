use facet::Facet;
use teamy_git_checks::ReviewTopic;
use teamy_git_decisions::Consensus;

/// A suggestion about a reviewer's stated interest. No source is sent.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct CheckFocus {
    pub suggested_topic: Option<ReviewTopic>,
    pub decision: Consensus,
}

impl CheckFocus {
    /// # Errors
    /// Rejects empty or long requests and model failures.
    pub async fn suggest(focus: &str) -> eyre::Result<Self> {
        let focus = focus.trim();
        eyre::ensure!(
            !focus.is_empty() && focus.len() <= 512,
            "Describe a review focus in 1 to 512 bytes."
        );
        let topics = ReviewTopic::ALL;
        let alternatives = topics
            .iter()
            .map(|t| t.keywords().to_owned())
            .collect::<Vec<_>>();
        let decision =
            Consensus::compare("Which topic best describes the text?", focus, &alternatives)
                .await?;
        let suggested_topic = decision.suggested_number.map(|n| topics[n - 1]);
        Ok(Self {
            suggested_topic,
            decision,
        })
    }
}
