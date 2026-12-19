use super::ResultSet;
use facet::Facet;

#[derive(Facet)]
#[facet(rename_all = "kebab-case")]
pub(super) struct Output {
    pub version: u32,
    pub task: String,
    pub model: String,
    pub provider: String,
    pub device: String,
    pub option_count: usize,
    pub best_option_id: String,
    pub result: ResultSet,
}
