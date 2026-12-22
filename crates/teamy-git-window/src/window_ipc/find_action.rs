use crate::domain::FindOptions;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum FindAction {
    Prompt,
    Search(FindOptions),
    Pick(usize),
    Next,
    Previous,
    Dismiss,
    Toggle,
}
