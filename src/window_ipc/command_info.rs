use facet::Facet;

/// A discoverable GUI action with its corresponding CLI command. The command
/// is a usage hint. Live IDs and any required revisions come from window show.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct CommandInfo {
    pub section: String,
    pub title: String,
    pub shortcut: Option<String>,
    pub cli: String,
    pub unavailable: Option<String>,
}
