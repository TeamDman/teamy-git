use super::CommandInfo;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct CommandPaletteSnapshot {
    pub query: String,
    pub selected_number: Option<usize>,
    pub commands: Vec<CommandInfo>,
}
