use super::Decision;
use facet::Facet;

/// Two local passes in opposite orders. Both replies use the original option
/// numbers so callers never have to reorder the visible list.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct Consensus {
    pub suggested_number: Option<usize>,
    pub forward: Decision,
    pub reversed: Decision,
}

impl Consensus {
    /// Check that changing candidate order preserves the model's preference.
    ///
    /// # Errors
    /// Returns errors from either decision and never substitutes a partial result.
    pub async fn compare(question: &str, excerpt: &str, choices: &[String]) -> eyre::Result<Self> {
        let forward = Decision::decide(question, excerpt, choices).await?;
        let reversed = choices.iter().rev().cloned().collect::<Vec<_>>();
        let other = Decision::decide(question, excerpt, &reversed).await?;
        Ok(Self::combine(forward, other))
    }

    fn combine(forward: Decision, mut other: Decision) -> Self {
        other.number = other.basis_points.len() + 1 - other.number;
        other.basis_points.reverse();
        let agreed = forward.number == other.number
            && Self::has_single_leader(&forward)
            && Self::has_single_leader(&other);
        Self {
            suggested_number: agreed.then_some(forward.number),
            forward,
            reversed: other,
        }
    }

    fn has_single_leader(reply: &Decision) -> bool {
        let best = reply.basis_points[reply.number - 1];
        reply
            .basis_points
            .iter()
            .filter(|&&weight| weight == best)
            .count()
            == 1
    }
}

#[test]
fn agreement_uses_original_numbers_and_rejects_position_bias_and_ties() {
    let sample = |number: usize, weights: [u16; 3]| Decision {
        model: "julia-1".into(),
        provider: "native".into(),
        device: "cpu".into(),
        number,
        basis_points: weights.into(),
    };
    let first = sample(1, [7000, 2000, 1000]);
    let last = sample(3, [1500, 500, 8000]);
    let agreement = Consensus::combine(first.clone(), last);
    assert_eq!(agreement.suggested_number, Some(1));
    assert_eq!(agreement.reversed.basis_points, [8000, 500, 1500]);
    assert_eq!(agreement.reversed.number, 1);
    assert_eq!(
        Consensus::combine(first.clone(), first.clone()).suggested_number,
        None
    );
    assert_eq!(
        Consensus::combine(first, sample(3, [0, 5000, 5000])).suggested_number,
        None
    );
}
