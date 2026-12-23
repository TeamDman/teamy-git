use super::ExplorerLayout;
use super::ExplorerScroll;
use super::ExplorerSort;
use super::RepoRelativePath;
use facet::Facet;

/// One revision-checked change to a saved file explorer.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ExplorerAction {
    Visibility(bool),
    Layout(ExplorerLayout),
    Sort(ExplorerSort),
    Expand(RepoRelativePath),
    Collapse(RepoRelativePath),
    ExpandAll,
    CollapseAll,
    Reveal,
    RevealPath(RepoRelativePath),
    Scroll(ExplorerScroll),
    HoverPreview(bool),
}
