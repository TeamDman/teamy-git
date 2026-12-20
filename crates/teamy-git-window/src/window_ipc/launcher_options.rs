use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent CLI switches can update several fields in one launcher request."
)]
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
    pub swap: bool,
    #[facet(default)]
    pub base_commit: Option<String>,
    #[facet(default)]
    pub base_prefix: Option<String>,
    #[facet(default)]
    pub tag_prefix: Option<String>,
    #[facet(default)]
    pub folder_prefix: Option<String>,
    #[facet(default)]
    pub clear_base_commit: bool,
    #[facet(default)]
    pub pair: Option<String>,
    #[facet(default)]
    pub batch: Vec<String>,
    #[facet(default)]
    pub all_sources: bool,
    #[facet(default)]
    pub all_jars: bool,
    #[facet(default)]
    pub clear_pair: bool,
    pub picker: Option<LauncherPicker>,
    #[facet(default)]
    pub query: Option<String>,
}

impl LauncherOptions {
    #[must_use]
    pub const fn changes_folder_inputs(&self) -> bool {
        self.swap
            || self.base.is_some()
            || self.head.is_some()
            || self.base_commit.is_some()
            || self.base_prefix.is_some()
            || self.tag_prefix.is_some()
            || self.folder_prefix.is_some()
            || self.clear_base_commit
    }
}
