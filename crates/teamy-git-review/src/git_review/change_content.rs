use super::LoadedBlobContent;
use crate::domain::ChangedFile;
use crate::domain::ContentFilter;
use crate::domain::FileChangeKind;
use crate::domain::GitFileMode;
use crate::domain::JarChange;
use crate::domain::JarKind;
use crate::domain::JavaFormatting;
use crate::domain::TextEquivalence;
use std::str;
use teamy_git_symbols::JavaSpacing;

pub(crate) struct ChangeContent {
    pub base: Vec<u8>,
    pub head: LoadedBlobContent,
    pub jar: Option<JarChange>,
}

impl ChangeContent {
    pub fn shared_text(&self, file: &ChangedFile) -> bool {
        file.base_blob_id == file.head_blob_id
            && matches!(self.head, LoadedBlobContent::Utf8Text { .. })
    }

    fn modified_text(&self, file: &ChangedFile) -> Option<(&str, &str, bool)> {
        if file.change_kind != FileChangeKind::Modified
            || file.old_path.is_some()
            || file.base_mode != file.head_mode
            || !file.base_mode.is_some_and(GitFileMode::is_regular_file)
            || self.base.contains(&0)
        {
            return None;
        }
        let LoadedBlobContent::Utf8Text { text, .. } = &self.head else {
            return None;
        };
        let java = file
            .path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("java"));
        Some((str::from_utf8(&self.base).ok()?, text, java))
    }

    pub fn classify(
        &self,
        file: &ChangedFile,
        include_spacing: bool,
    ) -> (Option<TextEquivalence>, Option<JavaFormatting>) {
        let Some((before, after, java)) = self.modified_text(file) else {
            return (None, None);
        };
        let exact = TextEquivalence::compare(before, after, java);
        if exact.is_some() || !java || !include_spacing {
            return (exact, None);
        }
        let spacing =
            TextEquivalence::bodies(before, after, true).and_then(|(left, right, banner_side)| {
                let evidence = JavaSpacing::compare(left, right)?;
                Some(JavaFormatting {
                    banner_side,
                    tokens: evidence.tokens,
                    multiline_endings: evidence.multiline_endings,
                    changed_gaps: evidence.changed_gaps,
                })
            });
        (None, spacing)
    }

    pub fn rust_formatting(&self, file: &ChangedFile) -> bool {
        file.path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"))
            && self
                .modified_text(file)
                .is_some_and(|(before, after, _)| super::rust_formatting::equivalent(before, after))
    }

    pub fn matches(&self, file: &ChangedFile, filter: ContentFilter) -> bool {
        let spacing = matches!(
            filter,
            ContentFilter::JavaSpacing | ContentFilter::Unclassified
        );
        let (exact, formatting) = self.classify(file, spacing);
        let rust_formatting = exact.is_none()
            && matches!(
                filter,
                ContentFilter::RustFormatting | ContentFilter::Unclassified
            )
            && self.rust_formatting(file);
        filter.matches(exact, formatting, rust_formatting)
    }

    pub fn base_anchorable(&self, file: &ChangedFile) -> bool {
        !self
            .jar
            .as_ref()
            .is_some_and(|change| change.kind.is_class() || change.kind == JarKind::ArchiveMetadata)
            && file.base_blob_id.is_some()
            && file.base_mode.is_some_and(GitFileMode::is_regular_file)
            && (self.shared_text(file)
                || (!self.base.contains(&0) && str::from_utf8(&self.base).is_ok()))
    }
}
