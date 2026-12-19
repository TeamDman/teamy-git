use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Copy, Debug, Facet, PartialEq, Eq, Hash)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum LauncherPicker {
    WorkspaceFolder,
    Workspace,
    Projects,
    Pulls,
    Pairs,
    Repository,
    BaseFolder,
    HeadFolder,
    BaseJar,
    HeadJar,
    BaseRevision,
    HeadRevision,
}
