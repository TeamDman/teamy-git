use super::Content;
use facet::Facet;

#[derive(Facet)]
pub(super) struct Choice {
    pub id: String,
    pub content: Content,
}
