use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum LauncherPicker {
    WorkspaceFolder,
    Workspace,
    Projects,
    Repository,
    BaseFolder,
    HeadFolder,
    BaseRevision,
    HeadRevision,
}
