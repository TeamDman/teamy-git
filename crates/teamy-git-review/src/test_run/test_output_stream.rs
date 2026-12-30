use facet::Facet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum TestOutputStream {
    Stdout,
    Stderr,
}
