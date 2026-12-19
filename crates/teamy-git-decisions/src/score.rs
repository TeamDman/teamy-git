use facet::Facet;

#[derive(Facet)]
#[facet(rename_all = "kebab-case")]
pub(super) struct Score {
    pub option_id: String,
    pub probability: f64,
}
