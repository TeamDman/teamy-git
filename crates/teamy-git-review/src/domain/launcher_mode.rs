use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum LauncherMode {
    #[default]
    Commits,
    Folders,
    Github,
    Jars,
}
