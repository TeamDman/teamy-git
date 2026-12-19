use arbitrary::Arbitrary;
use facet::Facet;

/// A concrete review question. A match is evidence to inspect, not a verdict.
#[derive(Arbitrary, Clone, Copy, Debug, Facet, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ReviewTopic {
    Guard,
    Boundary,
    SensitiveLog,
    LoopWork,
    Unfinished,
    Failure,
    Console,
    Tests,
    Conflict,
    EmptyCatch,
}

impl ReviewTopic {
    pub const ALL: [Self; 10] = [
        Self::Guard,
        Self::Boundary,
        Self::SensitiveLog,
        Self::LoopWork,
        Self::Unfinished,
        Self::Failure,
        Self::Console,
        Self::Tests,
        Self::Conflict,
        Self::EmptyCatch,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Guard => "Removed guard",
            Self::Boundary => "Boundary change",
            Self::SensitiveLog => "Sensitive logging",
            Self::LoopWork => "Work near a loop",
            Self::Unfinished => "Unfinished work",
            Self::Failure => "New failure path",
            Self::Console => "Debug output",
            Self::Tests => "Test coverage",
            Self::Conflict => "Merge marker",
            Self::EmptyCatch => "Empty catch",
        }
    }

    #[must_use]
    pub const fn question(self) -> &'static str {
        match self {
            Self::Guard => {
                "Was the removed guard replaced, or can invalid input reach the remaining code?"
            }
            Self::Boundary => {
                "Check the value at the boundary. Does the loop or condition still include the intended cases?"
            }
            Self::SensitiveLog => {
                "Does this log expose a password, secret or access token? Check how the value is masked."
            }
            Self::LoopWork => {
                "Is this load, scan or collection repeated for each item? Check the loop scope and cost."
            }
            Self::Unfinished => {
                "Should this TODO, FIXME or placeholder be resolved before merging?"
            }
            Self::Failure => {
                "Can this new exception or panic reach a caller that cannot handle it?"
            }
            Self::Console => "Should this diagnostic reach the console during normal use?",
            Self::Tests => "Is the assertion covered elsewhere, or should this disabled test run?",
            Self::Conflict => "Does the change contain an unresolved merge conflict?",
            Self::EmptyCatch => {
                "Which error is being ignored? Check whether the caller still needs to handle it."
            }
        }
    }

    /// Short alternatives used for finite-choice topic matching.
    #[must_use]
    pub const fn keywords(self) -> &'static str {
        match self {
            Self::Guard => "error handling / removed guard / validation",
            Self::Boundary => "off-by-one / boundary condition / equality",
            Self::SensitiveLog => "privacy / credentials / sensitive logging",
            Self::LoopWork => "performance / repeated work in loops",
            Self::Unfinished => "unfinished code / TODO / FIXME",
            Self::Failure => "exceptions / panics / crashes",
            Self::Console => "debug printing / console output",
            Self::Tests => "weakened tests / removed assertions",
            Self::Conflict => "unresolved merge conflict markers",
            Self::EmptyCatch => "ignored errors / empty catch",
        }
    }
}
