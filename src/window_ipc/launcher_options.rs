use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct LauncherOptions {
    pub mode: Option<LauncherMode>,
    pub repo: Option<String>,
    pub base: Option<String>,
    pub head: Option<String>,
    pub picker: Option<LauncherPicker>,
    #[facet(default)]
    pub query: Option<String>,
}
