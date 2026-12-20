use crate::CatchChange;
use crate::CodeChanges;
use crate::MethodKind;

impl MethodKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Removed => "Removed",
            Self::Bytecode => "Bytecode",
            Self::Signature => "Signature",
            Self::LineNumbersOnly => "Line numbers",
            Self::ReferencedConstant => "Constant ref.",
            Self::Unclassified => "Unclassified",
        }
    }
}

impl CatchChange {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DifferentType => "Catch type changed",
            Self::Layout => "Handler layout changed",
            Self::Reindexed => "Catch indices · same types",
        }
    }
}

impl CodeChanges {
    #[must_use]
    pub fn label(&self, kind: MethodKind) -> &'static str {
        match &self.pool_indices_only {
            Some(index) if index.same_symbols() => "Indices · same symbols",
            Some(index) if index.changed_symbols > 0 => "Indices · changed symbols",
            Some(_) => "Indices · unresolved",
            None if !self.instructions => {
                self.catch_change.map_or(kind.label(), CatchChange::label)
            }
            None => kind.label(),
        }
    }

    #[must_use]
    pub fn search_labels(&self, kind: MethodKind) -> String {
        let category = match kind {
            MethodKind::LineNumbersOnly => "line-numbers-only",
            MethodKind::ReferencedConstant => "referenced-constant",
            _ => kind.label(),
        };
        format!(
            "{category} {} {}",
            self.label(kind),
            self.catch_change.map_or("", CatchChange::label)
        )
    }
}
