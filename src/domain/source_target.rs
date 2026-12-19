use super::DiffSide;
use facet::Facet;

/// Target a line on either side, or a contiguous run of changes.
/// Numeric inputs are one-based, as in the diff gutter.
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum SourceTarget {
    Head(usize),
    Base(usize),
    Column {
        side: DiffSide,
        line: usize,
        column: usize,
    },
    Change(usize),
    Next,
    Previous,
}

impl SourceTarget {
    #[must_use]
    pub const fn line(side: DiffSide, line: usize, column: Option<usize>) -> Self {
        if let Some(column) = column {
            Self::Column { side, line, column }
        } else {
            match side {
                DiffSide::Head => Self::Head(line),
                DiffSide::Base => Self::Base(line),
            }
        }
    }

    #[must_use]
    pub const fn column(self) -> Option<usize> {
        if let Self::Column { column, .. } = self {
            Some(column)
        } else {
            None
        }
    }

    /// # Errors
    /// Requires a positive number or a direction for a change.
    pub fn change(input: &str) -> eyre::Result<Self> {
        match input {
            "next" => Ok(Self::Next),
            "previous" => Ok(Self::Previous),
            _ => Ok(Self::Change(
                input
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| eyre::eyre!("expected a change number, next or previous"))?,
            )),
        }
    }
}
