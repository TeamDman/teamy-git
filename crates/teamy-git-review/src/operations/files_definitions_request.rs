use super::OperationError;
use crate::domain::DefinitionScope;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;

/// An exact search or an unfiltered outline. Outline filters and caller-specific
/// local suggestions are applied to the result, outside the reusable lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesDefinitionsRequest {
    pub session_id: SessionId,
    pub symbol: Option<String>,
    pub path: Option<RepoRelativePath>,
    pub scope: DefinitionScope,
}

impl FilesDefinitionsRequest {
    pub(super) fn validate(&self) -> Result<(), OperationError> {
        if self.symbol.is_none() && self.path.is_none() {
            return Err(OperationError::invalid(
                "Specify a symbol or a path for its outline.",
            ));
        }
        if let Some(name) = &self.symbol
            && (name.is_empty()
                || name.contains(char::is_whitespace)
                || name.contains(char::is_control))
        {
            return Err(OperationError::invalid(
                "Enter one exact identifier without whitespace.",
            ));
        }
        Ok(())
    }
}
