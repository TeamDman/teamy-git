use crate::window_ipc::ShellRailMode;
use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ShellRailArg {
    Expanded,
    Icons,
    Hidden,
}

impl From<ShellRailArg> for ShellRailMode {
    fn from(value: ShellRailArg) -> Self {
        match value {
            ShellRailArg::Expanded => Self::Expanded,
            ShellRailArg::Icons => Self::Icons,
            ShellRailArg::Hidden => Self::Hidden,
        }
    }
}
