use arbitrary::Arbitrary;
use facet::Facet;
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum RenderModeArg {
    RenderedMarkdown,
    PlainSource,
}
