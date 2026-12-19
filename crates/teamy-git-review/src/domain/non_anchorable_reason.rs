use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Copy)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum NonAnchorableReason {
    GeneratedEvidence,
    BinaryContent,
    InvalidUtf8,
    DeletedOnHead,
    UnsupportedFileType,
}
