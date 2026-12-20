use arbitrary::Arbitrary;
use facet::Facet;

/// Navigate a launcher's list without submitting the review form.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ChoiceAction {
    /// Inspect the current selection.
    #[default]
    Current,
    First,
    Previous,
    Next,
    PageUp,
    PageDown,
    Last,
    /// Enter the selected folder or accept the selected file.
    Open,
    /// Choose this result for the field being edited.
    Choose,
    /// Fill the field with the folder currently being browsed.
    UseCurrent,
    /// Browse the parent directory.
    Up,
    /// Revisit the previous folder with its filter and selection.
    Back,
    /// Return to the form without choosing.
    Dismiss,
}
