use core::fmt;
use std::error::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitReviewError {
    RepositoryNotFound {
        path: String,
        detail: String,
    },
    MissingGitObject {
        oid: String,
        repo_path: String,
    },
    InvalidComparison {
        detail: String,
    },
    ReadFailed {
        operation: &'static str,
        detail: String,
    },
}

impl GitReviewError {
    pub(super) fn read(operation: &'static str) -> impl FnOnce(gix::Error) -> Self {
        move |error| Self::ReadFailed {
            operation,
            detail: error.to_string(),
        }
    }
    pub(super) fn invalid(detail: impl Into<String>) -> Self {
        Self::InvalidComparison {
            detail: detail.into(),
        }
    }
}

impl fmt::Display for GitReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RepositoryNotFound { path, detail } => {
                write!(f, "repository not found at {path}: {detail}")
            }
            Self::MissingGitObject { oid, repo_path } => {
                write!(f, "missing Git object {oid} in {repo_path}")
            }
            Self::InvalidComparison { detail } => write!(f, "invalid comparison: {detail}"),
            Self::ReadFailed { operation, detail } => {
                write!(f, "could not {operation}: {detail}")
            }
        }
    }
}

impl Error for GitReviewError {}
