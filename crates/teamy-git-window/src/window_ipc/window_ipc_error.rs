use crate::domain::Revision;
use core::fmt;
use std::error::Error;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowIpcError {
    NoReviewAttached {
        window_id: String,
    },
    WindowNotFoundOrStale {
        window_id: String,
    },
    Unauthorized {
        window_id: String,
    },
    ProtocolMismatch {
        expected: u32,
        found: u32,
    },
    WindowMismatch {
        expected: String,
        found: String,
    },
    RevisionConflict {
        detail: String,
        expected: Revision,
        actual: Revision,
    },
    OutputAlreadyExists {
        path: String,
    },
    InvalidInput {
        detail: String,
    },
    CaptureUnavailable {
        detail: String,
    },
    Transport {
        detail: String,
    },
    Io {
        path: String,
        detail: String,
    },
}
impl WindowIpcError {
    pub(super) fn io(path: &Path, error: impl fmt::Display) -> Self {
        Self::Io {
            path: path.display().to_string(),
            detail: error.to_string(),
        }
    }
    pub(super) fn transport(error: impl fmt::Display) -> Self {
        Self::Transport {
            detail: error.to_string(),
        }
    }
}
impl Error for WindowIpcError {}
impl fmt::Display for WindowIpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoReviewAttached { window_id } => {
                write!(
                    f,
                    "no review attached to window {window_id}. Use window attach --window {window_id} --session <id>."
                )
            }
            Self::WindowNotFoundOrStale { window_id } => {
                write!(f, "window not found or stale: {window_id}")
            }
            Self::Unauthorized { window_id } => write!(f, "unauthorized for window {window_id}"),
            Self::ProtocolMismatch { expected, found } => {
                write!(f, "protocol mismatch: expected {expected}, found {found}")
            }
            Self::WindowMismatch { expected, found } => {
                write!(f, "window mismatch: expected {expected}, found {found}")
            }
            Self::RevisionConflict {
                expected,
                actual,
                detail,
            } => {
                write!(f, "revision conflict: expected {expected}, actual {actual}")?;
                if !detail.is_empty() {
                    write!(f, ". {detail}")?;
                }
                Ok(())
            }
            Self::OutputAlreadyExists { path } => write!(f, "output already exists: {path}"),
            Self::InvalidInput { detail } => write!(f, "invalid input: {detail}"),
            Self::CaptureUnavailable { detail } => write!(f, "capture unavailable: {detail}"),
            Self::Transport { detail } => write!(f, "window transport error: {detail}"),
            Self::Io { path, detail } => write!(f, "{path}: {detail}"),
        }
    }
}
