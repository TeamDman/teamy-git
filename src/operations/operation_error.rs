use crate::domain::AnchorResolutionError;
use crate::domain::Revision;
use crate::git_review::GitReviewError;
use crate::store::StoreError;
use crate::store::StoredSession;
use core::fmt;
use std::error::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationError {
    Store(StoreError),
    Git(GitReviewError),
    Anchor(AnchorResolutionError),
    InvalidInput { detail: String },
    NotFound { entity: String, id: String },
}

impl OperationError {
    pub(super) fn invalid(detail: impl fmt::Display) -> Self {
        Self::InvalidInput {
            detail: detail.to_string(),
        }
    }

    pub(super) fn missing(entity: &str, id: impl fmt::Display) -> Self {
        Self::NotFound {
            entity: entity.into(),
            id: id.to_string(),
        }
    }
}

impl fmt::Display for OperationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(e) => e.fmt(f),
            Self::Git(e) => e.fmt(f),
            Self::Anchor(e) => e.fmt(f),
            Self::InvalidInput { detail } => write!(f, "invalid input: {detail}"),
            Self::NotFound { entity, id } => write!(f, "{entity} {id} not found"),
        }
    }
}

impl Error for OperationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Store(e) => Some(e),
            Self::Git(e) => Some(e),
            Self::Anchor(e) => Some(e),
            _ => None,
        }
    }
}

impl From<StoreError> for OperationError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<GitReviewError> for OperationError {
    fn from(error: GitReviewError) -> Self {
        Self::Git(error)
    }
}

impl From<AnchorResolutionError> for OperationError {
    fn from(error: AnchorResolutionError) -> Self {
        Self::Anchor(error)
    }
}

impl OperationError {
    pub(super) fn check_revision(session: &StoredSession, expected: Revision) -> Result<(), Self> {
        if session.revision != expected {
            return Err(StoreError::RevisionConflict {
                entity: "session".into(),
                id: session.session_id.to_string(),
                expected,
                actual: session.revision,
            }
            .into());
        }
        Ok(())
    }
}
