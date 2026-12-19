use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct LauncherOptions {
    pub mode: Option<LauncherMode>,
    #[facet(default)]
    pub session: Option<String>,
    #[facet(default)]
    pub pr: Option<u64>,
    #[facet(default)]
    pub merge_base: Option<String>,
    pub repo: Option<String>,
    #[facet(default)]
    pub url: Option<String>,
    pub base: Option<String>,
    pub head: Option<String>,
    #[facet(default)]
    pub base_commit: Option<String>,
    #[facet(default)]
    pub base_prefix: Option<String>,
    #[facet(default)]
    pub clear_base_commit: bool,
    #[facet(default)]
    pub pair: Option<String>,
    #[facet(default)]
    pub batch: Vec<String>,
    #[facet(default)]
    pub all_sources: bool,
    #[facet(default)]
    pub clear_pair: bool,
    pub picker: Option<LauncherPicker>,
    #[facet(default)]
    pub query: Option<String>,
}
