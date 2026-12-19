use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Copy)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum DraftStaleness {
    Fresh,
    StaleComparisonChanged,
    StaleBlobChanged,
    StaleFileMissing,
    StaleRangeInvalid,
}
