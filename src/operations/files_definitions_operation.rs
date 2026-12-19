use super::DefinitionMatch;
use super::FilesDefinitionsReport;
use super::FilesListOperation;
use super::OperationError;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::git_review::LoadedBlobContent;
use crate::store::SessionStore;
use teamy_git_symbols::SourceLanguage;

#[derive(Debug)]
pub struct FilesDefinitionsOperation;

impl FilesDefinitionsOperation {
    /// Search only changed, pinned, regular UTF-8 head files. Never fall
    /// through to a working tree, project configuration or language server.
    ///
    /// # Errors
    /// Returns validation, snapshot and grammar errors.
    pub fn execute(
        store: &SessionStore,
        session_id: SessionId,
        symbol: Option<String>,
        path: Option<RepoRelativePath>,
    ) -> Result<FilesDefinitionsReport, OperationError> {
        if symbol.is_none() && path.is_none() {
            return Err(OperationError::invalid(
                "Specify a symbol or a changed path for its outline.",
            ));
        }
        if let Some(name) = &symbol
            && (name.is_empty()
                || name.contains(char::is_whitespace)
                || name.contains(char::is_control))
        {
            return Err(OperationError::invalid(
                "Enter one exact identifier without whitespace.",
            ));
        }
        let session = store.load_session(&session_id)?;
        let (reader, mut files) = FilesListOperation::changes(&session)?;
        if let Some(name) = &path {
            files.retain(|file| &file.path == name);
            if files.is_empty() {
                return Err(OperationError::missing("changed file", name));
            }
        }
        let searched = FilesListOperation::map_files(&reader, files, |reader, file| {
            let Some(language) = file
                .path
                .extension()
                .and_then(SourceLanguage::for_extension)
                .filter(|lang| lang.has_declarations())
            else {
                if path.is_some() {
                    return Err(OperationError::invalid(
                        "Choose a Java, Rust, JavaScript or TypeScript source file.",
                    ));
                }
                return Ok(None);
            };
            let LoadedBlobContent::Utf8Text { blob_id, text } = reader.load_head_content(&file)?
            else {
                if path.is_some() {
                    return Err(OperationError::invalid(
                        "The selected file has no readable UTF-8 head text.",
                    ));
                }
                return Ok(None);
            };
            let mut definitions = Vec::new();
            for declaration in language
                .declarations(&text, symbol.as_deref())
                .map_err(OperationError::invalid)?
            {
                definitions.push(DefinitionMatch {
                    path: file.path.clone(),
                    blob_id: blob_id.clone(),
                    declaration,
                });
            }
            Ok(Some(definitions))
        })?;
        let files_searched = searched.iter().flatten().count();
        let definitions = searched.into_iter().flatten().flatten().collect();
        Ok(FilesDefinitionsReport {
            session_id,
            session_revision: session.revision,
            comparison: session.comparison,
            symbol,
            path,
            files_searched,
            recommendation: None,
            definitions,
            provenance: StateProvenance::Saved,
        })
    }
}
