use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Debug, Facet, PartialEq, Eq, Copy, Default)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum RenderMode {
    #[default]
    RenderedMarkdown,
    PlainSource,
    SplitMarkdown,
}
