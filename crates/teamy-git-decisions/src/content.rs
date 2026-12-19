use facet::Facet;

#[derive(Facet)]
pub(super) struct Content {
    text: String,
    visuals: Vec<()>,
}

impl Content {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.into(),
            visuals: Vec::new(),
        }
    }
}
