use super::WindowListEntry;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq)]

pub struct WindowListReport {
    pub windows: Vec<WindowListEntry>,
}
