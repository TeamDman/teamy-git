/// How two key sequences conflict when their scopes overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeySequenceConflictKind {
    /// Both bindings use the exact same key sequence.
    Exact,
    /// A single-stroke binding shares its stroke with the first stroke of a multi-stroke chord.
    PrefixShadow,
}
