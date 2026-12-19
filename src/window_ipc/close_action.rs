use facet::Facet;

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum CloseAction {
    Request,
    Cancel { edit: u64 },
    Save { edit: u64 },
    Discard { edit: u64 },
}
