use super::MODEL;
use super::Output;
use super::Request;
use super::process;
use eyre::ensure;
use facet::Facet;

/// The most likely option in the original order, with relative model weights.
/// A weight is not an estimate of correctness or severity.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct Decision {
    pub model: String,
    pub provider: String,
    pub device: String,
    /// One-based option number.
    pub number: usize,
    /// One value for each supplied option. 10000 corresponds to 100%.
    pub basis_points: Vec<u16>,
}

impl Decision {
    /// Run the installed local model once with text sent through stdin.
    ///
    /// # Errors
    /// Rejects invalid or excessive input, unavailable or failed inference,
    /// and responses that do not describe the original alternatives.
    pub async fn decide(question: &str, excerpt: &str, choices: &[String]) -> eyre::Result<Self> {
        let encoded = Request::encode(question, excerpt, choices)?;
        let bytes = process::run(encoded).await?;
        Self::decode(&bytes, choices.len())
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Probabilities are finite and bounded to 0..=1 before conversion to basis points"
    )]
    fn decode(bytes: &[u8], count: usize) -> eyre::Result<Self> {
        let response: Output = facet_json::from_slice(bytes)
            .map_err(|_redacted| eyre::eyre!("Invalid JSON from the local model."))?;
        let scores = response.result.scores;
        ensure!(
            response.version == 1
                && response.task == "finite-choice"
                && response.provider == "native"
                && response.model == MODEL
                && response.device == "cpu"
                && response.option_count == count
                && scores.len() == count,
            "Unexpected local decision format or option count."
        );
        let mut total = 0.;
        let mut basis_points = Vec::with_capacity(count);
        for (i, score) in scores.iter().enumerate() {
            ensure!(
                score.option_id == format!("choice-{}", i + 1)
                    && (0. ..=1.).contains(&score.probability),
                "Invalid option order or weight from the local model."
            );
            total += score.probability;
            basis_points.push((score.probability * 10000.).round() as u16);
        }
        let best = scores
            .iter()
            .position(|s| s.option_id == response.best_option_id)
            .ok_or_else(|| eyre::eyre!("Unknown option selected by the local model."))?;
        ensure!(
            (total - 1.).abs() <= 1e-5
                && scores
                    .iter()
                    .all(|s| s.probability <= scores[best].probability),
            "Inconsistent local model scores."
        );
        Ok(Self {
            model: response.model,
            provider: response.provider,
            device: response.device,
            number: best + 1,
            basis_points,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WIRE: &str = r#"{"version":1,"task":"finite-choice","model":"julia-1","provider":"native","device":"cpu","option-count":2,"best-option-id":"choice-2","result":{"scores":[{"option-id":"choice-1","logit":-0.123,"probability":0.1551},{"option-id":"choice-2","probability":0.8449}]}}"#;

    #[test]
    fn relative_scores_keep_the_original_numbers() {
        let reply = Decision::decode(WIRE.as_bytes(), 2).unwrap();
        assert_eq!(reply.basis_points, [1551, 8449]);
        assert_eq!(reply.number, 2);
    }

    #[test]
    fn reject_partial_duplicate_nonlocal_and_invalid_answers() {
        drop(Decision::decode(WIRE.as_bytes(), 3).unwrap_err());
        for (from, to) in [
            ("native", "remote"),
            ("cpu", "cuda"),
            ("julia-1", "other"),
            ("choice-1", "choice-2"),
            ("choice-2", "choice-3"),
            ("0.1551", "-0.5"),
            ("0.8449", "1.01"),
            ("0.8449", "0.75"),
            (
                r#""best-option-id":"choice-2""#,
                r#""best-option-id":"choice-1""#,
            ),
        ] {
            drop(Decision::decode(WIRE.replace(from, to).as_bytes(), 2).unwrap_err());
        }
        let private = "private excerpt";
        let error = Decision::decode(private.as_bytes(), 2).unwrap_err();
        assert!(!format!("{error:?}").contains(private));
    }

    #[test]
    fn inputs_are_bounded_and_sent_as_data() {
        let choices = ["a".into(), "b".into()];
        let text = "struct Test {\n // \"é\" @file {{template}}\n}";
        let wire = Request::encode("Pick", text, &choices).unwrap();
        assert!(wire.contains(r#"\"é\" @file {{template}}"#));
        assert!(wire.contains(r#""visuals":[]"#));
        drop(Request::encode("Pick", text, &choices[..1]).unwrap_err());
        drop(Request::encode("Pick", text, &vec!["a".into(); 21]).unwrap_err());
        drop(Request::encode("Pick", &"x".repeat(17000), &choices).unwrap_err());
    }

    #[tokio::test]
    #[ignore = "Requires the installed teamy-llm executable and a configured local Julia model"]
    async fn configured_local_model_can_choose() {
        let reply = Decision::decide(
            "Which method is invoked?",
            "The receiver is a JsonParser. It calls parser.parse(input).",
            &[
                "FileLoader.parse".into(),
                "JsonParser.parse".into(),
                "Program.parse".into(),
            ],
        )
        .await
        .unwrap();
        assert_eq!(reply.basis_points.len(), 3);
        assert!((1..=3).contains(&reply.number));
    }
}
