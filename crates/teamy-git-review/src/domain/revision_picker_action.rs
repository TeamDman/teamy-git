use arbitrary::Arbitrary;
use facet::Facet;

/// Actions on the launcher's temporary revision list. These never submit a review.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum RevisionPickerAction {
    /// Show or focus a choice without filling in the form.
    #[default]
    Current,
    First,
    Previous,
    Next,
    PageUp,
    PageDown,
    Last,
    /// Show the selected branch or tag's first-parent history.
    History,
    /// Append older commits to the current list.
    Older,
    /// Use this revision on the side being edited.
    Choose,
    /// Fill in both sides for just this commit relative to its first parent.
    Single,
    /// Return from history or dismiss the revision picker.
    Back,
}
