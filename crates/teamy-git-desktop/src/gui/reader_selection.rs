use crate::document::ReviewDocument;
use crate::domain::AnchorResolutionError;
use crate::domain::ByteRange;
use crate::domain::DiffSide;
use crate::domain::ReviewAnchor;
use crate::operations::SessionShowReport;
use std::ops::Range;

/// A source row and a rendered passage can have entirely different indices.
/// Only the latter depends on the Markdown parser's character mappings.
#[derive(Debug)]
pub(super) enum ReaderSelection {
    Source(DiffSide, Option<ByteRange>),
    Passage { block: usize, chars: Range<usize> },
}

impl ReaderSelection {
    pub(super) fn resolve(
        self,
        doc: &ReviewDocument,
        session: &SessionShowReport,
    ) -> Result<Option<ReviewAnchor>, AnchorResolutionError> {
        match self {
            Self::Source(_, None) => Ok(None),
            Self::Source(side, Some(bytes)) => doc
                .build_source_anchor(
                    session.source.clone(),
                    session.comparison.clone(),
                    side,
                    bytes,
                )
                .map(Some),
            Self::Passage { chars, .. } if chars.is_empty() => Ok(None),
            Self::Passage { block, chars } => doc
                .build_anchor(
                    session.source.clone(),
                    session.comparison.clone(),
                    block,
                    chars,
                )
                .map(Some),
        }
    }
}
