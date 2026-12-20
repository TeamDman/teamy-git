use super::FilesDiffOperation;
use super::OperationError as Error;
use crate::document::ReviewDocument;
use crate::document::SourceDiff;
use crate::domain::ChangedFile;
use crate::domain::ClassDisplay;
use crate::domain::ClassSelection;
use crate::domain::ClassView;
use crate::domain::JarChange;
use crate::domain::NonAnchorableReason;
use crate::domain::RenderMode;
use crate::git_review::FileHunkSummary;
use crate::git_review::GitReviewReader;
use std::str;
use teamy_git_jar::EntryChange;
use teamy_git_jar::bytecode_diff;
use teamy_git_jar::raw_class_diff;

impl FilesDiffOperation {
    /// Read the original class bytes, then render a separate text projection.
    /// None of its line numbers, offsets or syntax spans address the blobs.
    /// # Errors
    /// Rejects incompatible views, absent method keys and unreadable pins.
    pub fn class_document(
        reader: &GitReviewReader,
        file: ChangedFile,
        selection: &ClassSelection,
    ) -> Result<ReviewDocument, Error> {
        if !reader.is_class(&file.path) {
            return Err(Error::invalid(
                "Choose a changed .class entry in a JAR review.",
            ));
        }
        let pair = reader.read_blob_pair(&file)?;
        let listing = ClassListing::render(pair.base.as_deref(), pair.head.as_deref(), selection)?;
        let mut doc = Self::generated_document(
            file,
            pair.head.as_ref().map_or(0, Vec::len),
            listing.change,
            &listing.base,
            &listing.head,
        )?;
        doc.class = Some(listing.display);
        Ok(doc)
    }

    pub(super) fn zip_document(
        reader: &GitReviewReader,
        file: ChangedFile,
    ) -> Result<ReviewDocument, Error> {
        let pair = reader.read_blob_pair(&file)?;
        let before = pair.base.unwrap_or_default();
        let after = pair.head.unwrap_or_default();
        let change = JarChange::classify(&EntryChange {
            path: file.path.as_str(),
            base: Some(&before),
            head: Some(&after),
            metadata: true,
        });
        Self::generated_document(
            file,
            after.len(),
            change,
            str::from_utf8(&before).map_err(Error::invalid)?,
            str::from_utf8(&after).map_err(Error::invalid)?,
        )
    }

    pub(super) fn generated_document(
        file: ChangedFile,
        head_bytes: usize,
        change: JarChange,
        base: &str,
        head: &str,
    ) -> Result<ReviewDocument, Error> {
        let diff = Self::generated_diff(base, head)?;
        let mut doc = ReviewDocument::non_anchorable(
            file.path,
            file.old_path,
            file.head_blob_id,
            NonAnchorableReason::GeneratedEvidence,
            head_bytes,
            RenderMode::PlainSource,
        );
        doc.jar = Some(change);
        doc.source_diff = Some(diff);
        Ok(doc)
    }

    pub(super) fn generated_diff(base: &str, head: &str) -> Result<SourceDiff, Error> {
        let hunks = FileHunkSummary::compare(base.as_bytes(), head.as_bytes())?;
        let mut diff =
            SourceDiff::from_hunks(base, head, &hunks.added_lines, &hunks.deletions, false);
        for line in &mut diff.lines {
            line.head_bytes = None;
        }
        Ok(diff)
    }
}

pub(super) struct ClassListing {
    pub base: String,
    pub head: String,
    pub change: JarChange,
    pub display: Box<ClassDisplay>,
}

impl ClassListing {
    pub fn render(
        before: Option<&[u8]>,
        after: Option<&[u8]>,
        selection: &ClassSelection,
    ) -> Result<Self, Error> {
        selection.validate().map_err(Error::invalid)?;
        let method = selection
            .method
            .as_ref()
            .map(|m| (m.name.as_str(), m.descriptor.as_str()));
        let data = match selection.view {
            ClassView::Bytecode => bytecode_diff(before, after, method).map_err(Error::invalid)?,
            ClassView::Raw => raw_class_diff(before, after),
            ClassView::Source => {
                return Err(Error::invalid(
                    "Compare versions with bytecode or raw bytes. For Java source, open a single review.",
                ));
            }
        };
        Ok(Self {
            base: data.base.unwrap_or_default(),
            head: data.head.unwrap_or_default(),
            change: data.evidence.summary,
            display: Box::new(ClassDisplay {
                selection: selection.clone(),
                base: data.evidence.base,
                head: data.evidence.head,
                methods: data.evidence.methods,
                truncated: data.truncated,
                reference_head_line: data.reference_head_line,
                source: None,
                java_methods: Vec::new(),
            }),
        })
    }
}
