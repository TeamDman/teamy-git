use facet::Facet;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct TestCase {
    pub id: String,
    pub evidence: String,
}
