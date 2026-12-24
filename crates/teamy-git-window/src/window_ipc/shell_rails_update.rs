use super::ShellRailMode;
use facet::Facet;

/// Optional state updates for the Portal Shell Tabs, Main nav, and Resource nav rails.
#[derive(Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
pub struct ShellRailsUpdate {
    pub tabs: Option<ShellRailMode>,
    pub main: Option<ShellRailMode>,
    pub resource: Option<ShellRailMode>,
}
