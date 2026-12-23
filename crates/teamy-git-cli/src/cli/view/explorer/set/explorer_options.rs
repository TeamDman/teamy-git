use super::ExplorerHoverPreviewArg;
use super::ExplorerVisibilityArg;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerLayout;
use crate::domain::ExplorerSort;
use crate::domain::RepoRelativePath;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Apply one change to the explorer.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ExplorerOptions {
    /// Show or hide the explorer.
    #[facet(args::named)]
    pub visibility: Option<ExplorerVisibilityArg>,
    /// Show a flat list or a compact folder tree.
    #[facet(args::named)]
    pub layout: Option<ExplorerLayout>,
    /// Order changed files by path name or Git change status.
    #[facet(args::named)]
    pub sort: Option<ExplorerSort>,
    /// Preview the hovered file without clicking (on/off).
    #[facet(args::named)]
    pub hover_preview: Option<ExplorerHoverPreviewArg>,
    /// Open a changed folder and its parents in the tree.
    #[facet(args::named)]
    pub expand: Option<String>,
    /// Fold a changed folder and its descendants in the tree.
    #[facet(args::named)]
    pub collapse: Option<String>,
    /// Show all changed folders.
    #[facet(args::named, default)]
    pub expand_all: bool,
    /// Fold every folder.
    #[facet(args::named, default)]
    pub collapse_all: bool,
    /// Reveal the selected file in the tree.
    #[facet(args::named, default)]
    pub reveal: bool,
    /// Show a changed file in the tree without selecting it or opening a tab.
    #[facet(args::named)]
    pub reveal_path: Option<String>,
}

impl ExplorerOptions {
    /// # Errors
    /// Rejects conflicting options and invalid relative paths.
    pub fn action(self) -> eyre::Result<ExplorerAction> {
        let mut choices = [
            self.visibility
                .map(|v| ExplorerAction::Visibility(matches!(v, ExplorerVisibilityArg::Show))),
            self.layout.map(ExplorerAction::Layout),
            self.sort.map(ExplorerAction::Sort),
            self.hover_preview
                .map(|v| ExplorerAction::HoverPreview(matches!(v, ExplorerHoverPreviewArg::On))),
            self.expand
                .map(RepoRelativePath::parse)
                .transpose()?
                .map(ExplorerAction::Expand),
            self.collapse
                .map(RepoRelativePath::parse)
                .transpose()?
                .map(ExplorerAction::Collapse),
            self.expand_all.then_some(ExplorerAction::ExpandAll),
            self.collapse_all.then_some(ExplorerAction::CollapseAll),
            self.reveal.then_some(ExplorerAction::Reveal),
            self.reveal_path
                .map(RepoRelativePath::parse)
                .transpose()?
                .map(ExplorerAction::RevealPath),
        ]
        .into_iter()
        .flatten();
        let (Some(action), None) = (choices.next(), choices.next()) else {
            eyre::bail!(
                "Choose one of --visibility, --layout, --sort, --hover-preview, --expand, --collapse, --expand-all, --collapse-all, --reveal or --reveal-path."
            );
        };
        Ok(action)
    }
}
