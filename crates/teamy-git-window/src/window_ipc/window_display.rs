use facet::Facet;

/// The renderer hosting this IPC endpoint is fixed for its lifetime.
#[derive(Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WindowDisplay {
    #[default]
    Native,
    Headless,
}
