use facet::Facet;

/// Visual presentation mode for a Portal Shell navigation or tab rail.
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ShellRailMode {
    /// Expanded with icons and text labels.
    Expanded,
    /// Horizontally collapsed to icons only.
    Icons,
    /// Vertically collapsed upward out of the side layout.
    Hidden,
}
