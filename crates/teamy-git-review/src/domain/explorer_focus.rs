use super::ExplorerAnchor;
use arbitrary::Arbitrary;
use facet::Facet;

/// Keyboard and CLI navigation over the visible Explorer's logical rows.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ExplorerRowAction {
    #[default]
    Current,
    First,
    Last,
    Next,
    Previous,
    PageUp,
    PageDown,
    Left,
    Right,
    Open,
    Clear,
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ExplorerFocus {
    Row(ExplorerAnchor),
    Action(ExplorerRowAction),
}
