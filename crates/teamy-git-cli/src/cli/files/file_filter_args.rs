use crate::domain::ContentFilter;
use crate::domain::FileChangeKind;
use crate::domain::FileFilter;
use crate::domain::JarKind;
use crate::domain::ReviewStatus;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FileFilterArgs {
    /// Match all words against the current or previous path, ignoring case.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Limit to added, modified, renamed or deleted files.
    #[facet(args::named)]
    pub kind: Option<FileChangeKind>,
    /// Limit to pending or reviewed paths.
    #[facet(args::named)]
    pub status: Option<ReviewStatus>,
    /// Choose banner, endings, equivalent (either), other, java-spacing, rust-formatting or unclassified.
    #[facet(args::named)]
    pub content: Option<ContentFilter>,
    /// Filter JARs by bytecode, signature, line-numbers-only, resource, class-added, class-removed, unclassified or archive-metadata.
    #[facet(args::named)]
    pub jar_kind: Option<JarKind>,
}

impl From<FileFilterArgs> for FileFilter {
    fn from(args: FileFilterArgs) -> Self {
        Self {
            query: args.query.unwrap_or_default(),
            kind: args.kind,
            status: args.status,
            content: args.content,
            jar_kind: args.jar_kind,
        }
    }
}
