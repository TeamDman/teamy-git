use super::FilesDiffOperation;
use super::FilesListOperation;
use super::OperationError;
use crate::document::SourceDiff;
use crate::domain::ChangedFile;
use crate::domain::ClassSelection;
use crate::domain::EolMode;
use crate::domain::FileFilter;
use crate::domain::JarKind;
use crate::domain::RenderMode;
use crate::git_review::GitReviewReader;

/// Cross-file results use a reproducible coordinate system. Class searches
/// always use the default bytecode listing, independent of a live window's
/// method, raw bytes or opt-in decompiler state.
pub(super) struct SearchDocument {
    pub diff: Option<SourceDiff>,
    pub listing: Option<JarKind>,
    pub truncated: bool,
}

impl SearchDocument {
    pub fn load(
        reader: &GitReviewReader,
        file: &mut ChangedFile,
        filter: &FileFilter,
        eol: EolMode,
    ) -> Result<Option<Self>, OperationError> {
        let class = reader.is_class(&file.path);
        let metadata = reader.is_metadata(&file.path);
        if class || metadata {
            if filter.jar_kind.is_some_and(|kind| {
                if class {
                    !kind.is_class()
                } else {
                    kind != JarKind::ArchiveMetadata
                }
            }) || filter.content.is_some_and(|kind| !kind.matches(None, None))
            {
                return Ok(None);
            }
            let doc = if class {
                FilesDiffOperation::class_document(
                    reader,
                    file.clone(),
                    &ClassSelection::default(),
                )?
            } else {
                FilesDiffOperation::zip_document(reader, file.clone())?
            };
            if !filter.matches_jar(doc.jar.as_ref()) {
                return Ok(None);
            }
            return Ok(Some(Self {
                listing: doc.jar.map(|entry| entry.kind),
                truncated: doc.class.is_some_and(|class| class.truncated),
                diff: doc.source_diff,
            }));
        }
        let Some(content) = FilesListOperation::matching_content(reader, file, filter, eol)? else {
            return Ok(None);
        };
        let diff = FilesDiffOperation::source_diff(file, &content, RenderMode::PlainSource, false);
        Ok(Some(Self {
            diff,
            listing: None,
            truncated: false,
        }))
    }
}
