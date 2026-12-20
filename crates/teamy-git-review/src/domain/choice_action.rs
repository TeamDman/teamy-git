use arbitrary::Arbitrary;
use facet::Facet;

/// Navigate the launcher's list and act on a visible result.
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
    /// Enter a folder, accept a file or open the selected GitHub review.
    Open,
    /// Fill a path field or open the selected GitHub review.
    Choose,
    /// Fill the field with the folder currently being browsed.
    UseCurrent,
    /// Browse the parent directory.
    Up,
    /// Revisit the previous folder with its filter and selection.
    Back,
    /// Return to the form without choosing.
    Dismiss,
    /// Fetch the next page of pull requests.
    More,
    /// Show the Windows folder or JAR dialog for this picker.
    Native,
}
