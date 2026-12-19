use super::ChangeDifference;
use super::ChangeOverlap;
use super::FileChangeKind;
use super::FileFilter;
use facet::Facet;

#[derive(Clone, Debug, Default, Facet, PartialEq, Eq)]
pub struct CompareFilter {
    pub query: String,
    pub kind: Option<FileChangeKind>,
    pub overlap: Option<ChangeOverlap>,
    #[facet(default)]
    pub difference: Option<ChangeDifference>,
    pub unseen: bool,
}

impl CompareFilter {
    /// Choosing a reason implies the Different group. Reject contradictory
    /// filters rather than silently changing what the caller asked for.
    /// # Errors
    /// A reason cannot apply to a path with only one distinct change.
    pub fn with_difference(mut self, difference: Option<ChangeDifference>) -> eyre::Result<Self> {
        if difference.is_some() {
            eyre::ensure!(
                self.overlap.is_none_or(|o| o == ChangeOverlap::Different),
                "Use --difference alone or with --overlap different."
            );
            self.overlap = Some(ChangeOverlap::Different);
        }
        self.difference = difference;
        Ok(self)
    }

    /// Apply the same name and change-kind rules to each version of a path.
    #[must_use]
    pub fn paths(&self) -> FileFilter {
        FileFilter {
            query: self.query.clone(),
            kind: self.kind,
            status: None,
            content: None,
            jar_kind: None,
        }
    }
}
