use crate::domain::Revision;
use core::fmt;
use std::error::Error;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    NotFound {
        entity: String,
        id: String,
    },
    AlreadyExists {
        entity: String,
        id: String,
    },
    RevisionConflict {
        entity: String,
        id: String,
        expected: Revision,
        actual: Revision,
    },
    UnsupportedSchemaVersion {
        path: String,
        found: u32,
        supported: u32,
    },
    CorruptFile {
        path: String,
        detail: String,
    },
    Io {
        path: String,
        detail: String,
    },
    Validation {
        detail: String,
    },
}

impl StoreError {
    pub(super) fn io(path: &Path, error: impl fmt::Display) -> Self {
        Self::Io {
            path: path.display().to_string(),
            detail: error.to_string(),
        }
    }

    pub(super) fn corrupt(path: &Path, error: impl fmt::Display) -> Self {
        Self::CorruptFile {
            path: path.display().to_string(),
            detail: error.to_string(),
        }
    }

    pub(crate) fn invalid(error: impl fmt::Display) -> Self {
        Self::Validation {
            detail: error.to_string(),
        }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { entity, id } => write!(f, "{entity} {id} not found"),
            Self::AlreadyExists { entity, id } => write!(f, "{entity} {id} already exists"),
            Self::RevisionConflict {
                entity,
                id,
                expected,
                actual,
            } => write!(
                f,
                "{entity} {id} expected revision {expected}, found {actual}"
            ),
            Self::UnsupportedSchemaVersion {
                path,
                found,
                supported,
            } => write!(
                f,
                "{path} uses schema {found}, supported version is {supported}"
            ),
            Self::CorruptFile { path, detail } => write!(f, "corrupt file {path}: {detail}"),
            Self::Io { path, detail } => write!(f, "I/O failure at {path}: {detail}"),
            Self::Validation { detail } => write!(f, "invalid store data: {detail}"),
        }
    }
}

impl Error for StoreError {}
