use crate::domain::BlobId;
use crate::domain::ByteRange;
use crate::domain::DiffSide;
use crate::domain::DraftId;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use core::fmt;
use facet::Facet;

/// Input may contain unpublished comments. Never include it in diagnostics.
#[derive(Clone, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum EditorAction {
    Comment {
        path: RepoRelativePath,
        #[facet(default)]
        side: DiffSide,
        blob_id: BlobId,
        byte_range: ByteRange,
        expected_session_revision: Revision,
        body: Option<String>,
    },
    Edit {
        draft_id: DraftId,
        expected_session_revision: Revision,
        body: Option<String>,
    },
    Save {
        edit: u64,
    },
    Discard {
        edit: u64,
    },
    Reload {
        edit: u64,
    },
}

impl fmt::Debug for EditorAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Comment { .. } => "Comment(<redacted>)",
            Self::Edit { .. } => "Edit(<redacted>)",
            Self::Save { .. } => "Save",
            Self::Discard { .. } => "Discard",
            Self::Reload { .. } => "Reload",
        })
    }
}
