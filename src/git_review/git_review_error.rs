use core::fmt;
use std::error::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitReviewError {
    RepositoryNotFound { path: String, detail: String },
    MissingGitObject { oid: String, repo_path: String },
    InvalidComparison { detail: String },
    GitCommandFailed { command: String, detail: String },
}

impl GitReviewError {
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
            Self::GitCommandFailed { command, detail } => {
                write!(f, "git {command} failed: {detail}")
            }
        }
    }
}

impl Error for GitReviewError {}
