use super::Score;
use facet::Facet;

#[derive(Facet)]
pub(super) struct ResultSet {
    pub scores: Vec<Score>,
}
