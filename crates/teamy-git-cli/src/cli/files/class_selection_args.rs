use crate::domain::ClassSelection;
use crate::domain::ClassView;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ClassSelectionArgs {
    /// Show JVM bytecode (default) or raw bytes. Source requires a single review and configured Vineflower.
    #[facet(args::named)]
    pub class_view: Option<ClassView>,
    /// Show a changed method by its JVM name. Requires --descriptor.
    #[facet(args::named)]
    pub method: Option<String>,
    /// Full JVM method descriptor, including return type, e.g. '(I)I'.
    #[facet(args::named)]
    pub descriptor: Option<String>,
}

impl ClassSelectionArgs {
    /// # Errors
    /// Rejects partial method identities and incompatible options.
    pub fn parse(self) -> eyre::Result<Option<ClassSelection>> {
        ClassSelection::parse(self.class_view, self.method, self.descriptor)
    }
}
