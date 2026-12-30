/// Only the active pane participates. Selection is a subset of Review,
/// and Form is a subset of Launcher, outside a review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Window,
    OutsideReview,
    Launcher,
    Form,
    Review,
    Selection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyContext {
    Blocked,
    Other,
    Launcher,
    Form,
    Review,
    Selection,
}

impl Scope {
    #[must_use]
    pub const fn matches(self, context: HotkeyContext) -> bool {
        use HotkeyContext as C;
        match self {
            Self::Window => !matches!(context, C::Blocked),
            Self::OutsideReview => matches!(context, C::Other | C::Launcher | C::Form),
            Self::Launcher => matches!(context, C::Launcher | C::Form),
            Self::Form => matches!(context, C::Form),
            Self::Review => matches!(context, C::Review | C::Selection),
            Self::Selection => matches!(context, C::Selection),
        }
    }

    pub(super) fn overlaps(self, other: Self) -> bool {
        use HotkeyContext as C;
        [C::Other, C::Launcher, C::Form, C::Review, C::Selection]
            .into_iter()
            .any(|ctx| self.matches(ctx) && other.matches(ctx))
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Window => "Window",
            Self::OutsideReview => "Outside review",
            Self::Launcher => "Launcher",
            Self::Form => "New review form",
            Self::Review => "In review",
            Self::Selection => "Review selection",
        }
    }
}
