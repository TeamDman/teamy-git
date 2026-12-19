use crate::operations::TagMatching;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct TagMatchingArgs {
    /// Match local tags in the base repository by literal prefix, for example 4.34.0-.
    #[facet(args::named)]
    pub tag_prefix: Option<String>,
    /// Strip this prefix from each head folder name before matching a tag, for example mc-.
    #[facet(args::named)]
    pub folder_prefix: Option<String>,
    /// Exact subdirectory inside each Git revision. Omit to use the whole tree.
    #[facet(args::named)]
    pub base_prefix: Option<String>,
}

impl TagMatchingArgs {
    pub(super) fn parse(&self) -> eyre::Result<Option<TagMatching>> {
        TagMatching::parse(
            self.tag_prefix.as_deref(),
            self.folder_prefix.as_deref(),
            self.base_prefix.as_deref(),
        )
    }
}
