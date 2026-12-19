use facet::Facet;

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(deny_unknown_fields)]
pub struct ScrollAnchor {
    pub block_index: usize,
    pub byte_offset: Option<usize>,
}
