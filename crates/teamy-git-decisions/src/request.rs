use super::Choice;
use super::Content;
use super::MODEL;
use super::OPTIONS;
use eyre::ensure;
use facet::Facet;

#[derive(Facet)]
pub(super) struct Request {
    version: u32,
    model: String,
    question: String,
    input: Content,
    options: Vec<Choice>,
}

impl Request {
    pub fn encode(question: &str, text: &str, choices: &[String]) -> eyre::Result<String> {
        ensure!(
            OPTIONS.contains(&choices.len()),
            "Choose between 2 and 20 options."
        );
        ensure!(
            !text.trim().is_empty() && text.len() <= 16 * 1024,
            "The review excerpt is empty or too long."
        );
        ensure!(
            !question.trim().is_empty() && question.len() <= 512,
            "Invalid decision question."
        );
        ensure!(
            choices
                .iter()
                .all(|value| !value.trim().is_empty() && value.len() <= 512),
            "A candidate label is empty or too long."
        );
        let request = Self {
            version: 1,
            model: MODEL.into(),
            question: question.into(),
            input: Content::new(text),
            options: choices
                .iter()
                .enumerate()
                .map(|(i, label)| Choice {
                    id: format!("choice-{}", i + 1),
                    content: Content::new(label),
                })
                .collect(),
        };
        facet_json::to_string(&request)
            .map_err(|_redacted| eyre::eyre!("Cannot prepare the local decision."))
    }
}
