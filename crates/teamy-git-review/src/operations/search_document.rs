use super::FilesDiffOperation;
use super::FilesListOperation;
use super::OperationError;
use crate::document::SourceDiff;
use crate::domain::ChangedFile;
use crate::domain::EolMode;
use crate::domain::FileFilter;
use crate::domain::JarKind;
use crate::domain::RenderMode;
use crate::git_review::GitReviewReader;
use teamy_git_jar::ClassComparison;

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
        if (class || metadata)
            && filter
                .content
                .is_some_and(|kind| !kind.matches(None, None, false))
        {
            return Ok(None);
        }
        if class {
            return Self::class(reader, file, filter);
        }
        if metadata {
            if filter
                .jar_kind
                .is_some_and(|kind| kind != JarKind::ArchiveMetadata)
            {
                return Ok(None);
            }
            let doc = FilesDiffOperation::zip_document(reader, file.clone())?;
            return Ok(Some(Self {
                listing: Some(JarKind::ArchiveMetadata),
                truncated: false,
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

    fn class(
        reader: &GitReviewReader,
        file: &ChangedFile,
        filter: &FileFilter,
    ) -> Result<Option<Self>, OperationError> {
        // Presence is certain before reading either side. A malformed new or
        // removed class still counts as unclassified, so keep those candidates.
        if filter.jar_kind.is_some_and(|kind| match kind {
            JarKind::Unclassified => false,
            JarKind::ClassAdded => file.base_blob_id.is_some(),
            JarKind::ClassRemoved => file.head_blob_id.is_some(),
            JarKind::Bytecode | JarKind::Signature | JarKind::LineNumbersOnly => {
                file.head_blob_id.is_none() || file.base_blob_id.is_none()
            }
            _ => true,
        }) {
            return Ok(None);
        }
        let pair = reader.read_blob_pair(file)?;
        let comparison = ClassComparison::new(pair.base.as_deref(), pair.head.as_deref());
        if !filter.matches_jar(Some(&comparison.evidence().summary)) {
            return Ok(None);
        }
        let data = comparison.bytecode(None).map_err(OperationError::invalid)?;
        let diff = FilesDiffOperation::generated_diff(
            data.base.as_deref().unwrap_or_default(),
            data.head.as_deref().unwrap_or_default(),
        )?;
        Ok(Some(Self {
            listing: Some(data.evidence.summary.kind),
            truncated: data.truncated,
            diff: Some(diff),
        }))
    }
}
