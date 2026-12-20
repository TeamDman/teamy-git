use super::DiffOptions;
use super::FilesDiffReport;
use super::FilesListOperation;
use super::JavaClassSource;
use super::OperationError;
use crate::document::BaseSource;
use crate::document::DocumentContentState;
use crate::document::ReviewDocument;
use crate::document::SourceDiff;
use crate::domain::ChangedFile;
use crate::domain::ClassSelection;
use crate::domain::ClassView;
use crate::domain::EolMode;
use crate::domain::GitFileMode;
use crate::domain::NonAnchorableReason;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::git_review::ChangeContent;
use crate::git_review::GitReviewReader;
use crate::git_review::LoadedBlobContent;
use crate::store::SessionStore;
use std::str;
use teamy_cancellation::CancellationScope;
use teamy_cancellation::CancellationToken;

#[derive(Debug)]
pub struct FilesDiffOperation;

impl FilesDiffOperation {
    /// # Errors
    /// Returns saved session, missing path or pinned object read failures.
    pub fn execute(
        store: &SessionStore,
        session_id: SessionId,
        path: &RepoRelativePath,
        context: Option<usize>,
        syntax: bool,
    ) -> Result<FilesDiffReport, OperationError> {
        Self::with_options(
            store,
            session_id,
            path,
            DiffOptions {
                context,
                syntax,
                ..DiffOptions::default()
            },
        )
    }

    /// Read a pinned diff and apply optional annotations before filtering.
    /// # Errors
    /// Returns saved session, missing path or pinned object read failures.
    pub fn with_options(
        store: &SessionStore,
        session_id: SessionId,
        path: &RepoRelativePath,
        options: DiffOptions,
    ) -> Result<FilesDiffReport, OperationError> {
        Self::with_selection(store, session_id, path, options, None)
    }

    /// Select a bytecode, raw or Java presentation for a changed class.
    /// # Errors
    /// Reports missing pins or invalid class and method selections.
    pub fn with_selection(
        store: &SessionStore,
        session_id: SessionId,
        path: &RepoRelativePath,
        options: DiffOptions,
        selection: Option<&ClassSelection>,
    ) -> Result<FilesDiffReport, OperationError> {
        Self::with_cancellation(store, session_id, path, options, selection, None)
    }

    /// Read a selected view with a caller's cancellation scope for optional Java.
    /// # Errors
    /// Reports saved review, selection and source provider errors.
    pub fn with_cancellation(
        store: &SessionStore,
        session_id: SessionId,
        path: &RepoRelativePath,
        options: DiffOptions,
        selection: Option<&ClassSelection>,
        cancel: Option<&CancellationScope>,
    ) -> Result<FilesDiffReport, OperationError> {
        let DiffOptions {
            context,
            syntax,
            eol,
            inline,
            split,
        } = options;
        let session = store.load_session(&session_id)?;
        let (reader, file) = FilesListOperation::change(&session, path)?;
        let base_blob_id = file.base_blob_id.clone();
        let change_kind = file.change_kind;
        let base_mode = file.base_mode;
        let head_mode = file.head_mode;
        let mut doc = if let Some(selection) = selection {
            if selection.view == ClassView::Source {
                let load = |scope: &CancellationScope| {
                    JavaClassSource::load(store, &reader, file, selection, scope)
                };
                let source = match cancel {
                    Some(scope) => load(scope),
                    None => CancellationToken::new().with_scope(|scope| load(&scope)),
                }
                .map_err(OperationError::invalid)?;
                source.document(selection, syntax)?
            } else {
                Self::class_document(&reader, file, selection)?
            }
        } else {
            Self::aligned_document(&reader, file, RenderMode::PlainSource, syntax, eol)?
        };
        if (inline || split)
            && let Some(diff) = doc.source_diff.as_mut()
        {
            diff.mark_inline_edits();
        }
        let reason = match doc.state {
            DocumentContentState::NonAnchorable { reason, .. } => Some(reason),
            DocumentContentState::Anchorable { .. } => None,
        };
        let diff = doc.source_diff.unwrap_or_default();
        let base_text_unavailable = diff.base_text_unavailable;
        let aligned_crlf_lines = diff.aligned_crlf_lines;
        let (lines, split_rows) = diff.into_rows(context, split);
        Ok(FilesDiffReport {
            session_id,
            session_revision: session.revision,
            path: doc.path,
            old_path: doc.old_path,
            change_kind,
            base_mode,
            head_mode,
            base_text_unavailable,
            eol,
            aligned_crlf_lines,
            base_blob_id,
            head_blob_id: doc.blob_id,
            non_anchorable_reason: reason,
            jar: doc.jar,
            class: doc.class,
            lines,
            split_rows,
            provenance: StateProvenance::Saved,
        })
    }

    /// # Errors
    /// Returns failures reading the pinned objects or constructing the review document.
    pub fn document(
        reader: &GitReviewReader,
        file: ChangedFile,
        mode: RenderMode,
        syntax: bool,
    ) -> Result<ReviewDocument, OperationError> {
        Self::aligned_document(reader, file, mode, syntax, EolMode::Exact)
    }

    /// Choose the line comparison used to build source and rendered hunks.
    /// # Errors
    /// Returns errors reading or comparing the original pinned text.
    #[tracing::instrument(name = "load_pinned_document", level = "info", skip_all)]
    pub fn aligned_document(
        reader: &GitReviewReader,
        mut file: ChangedFile,
        mode: RenderMode,
        syntax: bool,
        eol: EolMode,
    ) -> Result<ReviewDocument, OperationError> {
        if reader.is_class(&file.path) {
            return Self::class_document(reader, file, &ClassSelection::default());
        }
        if reader.is_metadata(&file.path) {
            return Self::zip_document(reader, file);
        }
        let content = reader.read_aligned(&mut file, eol)?;
        let source_diff = tracing::info_span!("build_source_diff")
            .in_scope(|| Self::source_diff(&file, &content, mode, syntax));
        let shared = content.shared_text(&file);
        let base = file
            .base_blob_id
            .filter(|_| file.base_mode.is_some_and(GitFileMode::is_regular_file))
            .and_then(|blob_id| {
                let text = if shared {
                    None
                } else if content.base.contains(&0) {
                    return None;
                } else {
                    Some(String::from_utf8(content.base).ok()?)
                };
                Some(BaseSource { blob_id, text })
            });
        let mut doc = tracing::info_span!("map_document_text").in_scope(|| match content.head {
            LoadedBlobContent::Utf8Text { blob_id, text } if mode == RenderMode::PlainSource => {
                ReviewDocument::raw_source(
                    file.path,
                    file.old_path,
                    blob_id,
                    text,
                    &file.added_lines,
                )
            }
            LoadedBlobContent::Utf8Text { blob_id, text } => ReviewDocument::from_utf8(
                file.path,
                file.old_path,
                blob_id,
                text,
                &file.added_lines,
                &file.deletions,
                mode,
            ),
            LoadedBlobContent::NonAnchorable {
                blob_id,
                reason,
                byte_len,
            } => ReviewDocument::non_anchorable(
                file.path,
                file.old_path,
                blob_id,
                reason,
                byte_len,
                mode,
            ),
        });
        doc.base = base;
        doc.jar = content.jar;
        doc.source_diff = source_diff;
        Ok(doc)
    }

    pub(super) fn source_diff(
        file: &ChangedFile,
        content: &ChangeContent,
        mode: RenderMode,
        syntax: bool,
    ) -> Option<SourceDiff> {
        let before = str::from_utf8(&content.base)
            .ok()
            .filter(|text| !text.contains('\0'));
        let mut source_diff = match (&content.head, mode) {
            (
                LoadedBlobContent::Utf8Text { text, .. },
                RenderMode::PlainSource | RenderMode::SplitMarkdown,
            ) => {
                if let Some(base) = before {
                    Some(SourceDiff::build(file, base, text))
                } else {
                    Some(SourceDiff::head_only(text))
                }
            }
            (
                LoadedBlobContent::NonAnchorable {
                    reason: NonAnchorableReason::DeletedOnHead,
                    ..
                },
                _,
            ) => before
                .filter(|_| {
                    file.base_blob_id.is_some() && file.base_mode != Some(GitFileMode::Submodule)
                })
                .map(|base| SourceDiff::build(file, base, "")),
            _ => None,
        };
        if syntax && let Some(diff) = &mut source_diff {
            let head = match &content.head {
                LoadedBlobContent::Utf8Text { text, .. } => Some(text.as_str()),
                LoadedBlobContent::NonAnchorable { .. } => None,
            };
            diff.highlight_paths(&file.path, file.old_path.as_ref(), before, head);
        }
        source_diff
    }
}
