use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Copy, Default)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum RenderMode {
    #[default]
    RenderedMarkdown,
    PlainSource,
}
