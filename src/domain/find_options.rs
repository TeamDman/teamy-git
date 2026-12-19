use facet::Facet;
use std::fmt;

/// A single literal fragment of a line or displayed Markdown block.
#[derive(Clone, Default, Facet, PartialEq, Eq)]
pub struct FindOptions {
    pub text: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
}

impl fmt::Debug for FindOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FindOptions")
            .field("case_sensitive", &self.case_sensitive)
            .field("whole_word", &self.whole_word)
            .finish_non_exhaustive()
    }
}
