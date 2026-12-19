use super::StoreError;
use crate::domain::Revision;
use crate::domain::SessionId;
use facet::Facet;
use std::path::Path;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq)]
pub struct SchemaHeader {
    pub schema_version: u32,
}

impl SchemaHeader {
    /// # Errors
    /// Rejects malformed headers and versions this reader cannot interpret.
    #[tracing::instrument(name = "check_schema_header", level = "info", skip_all)]
    pub fn preflight(path: &Path, json: &str) -> Result<u32, StoreError> {
        let header: Self = facet_json::from_str(json).map_err(|e| StoreError::corrupt(path, e))?;
        if header.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(StoreError::UnsupportedSchemaVersion {
                path: path.display().to_string(),
                found: header.schema_version,
                supported: CURRENT_SCHEMA_VERSION,
            });
        }
        Ok(header.schema_version)
    }

    pub(super) fn validate(
        version: u32,
        revision: Revision,
        session_id: &SessionId,
    ) -> Result<(), StoreError> {
        if version != CURRENT_SCHEMA_VERSION {
            return Err(StoreError::invalid(format!("unsupported schema {version}")));
        }
        Revision::new(revision.value()).map_err(StoreError::invalid)?;
        SessionId::parse(session_id.as_str()).map_err(StoreError::invalid)?;
        Ok(())
    }
}
