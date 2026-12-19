use facet::Facet;

#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum LineEnding {
    Lf,
    Crlf,
    Missing,
}

impl LineEnding {
    pub(crate) fn split(raw: &str) -> (&str, Self) {
        if let Some(text) = raw.strip_suffix("\r\n") {
            (text, Self::Crlf)
        } else if let Some(text) = raw.strip_suffix('\n') {
            (text, Self::Lf)
        } else {
            (raw, Self::Missing)
        }
    }
}
