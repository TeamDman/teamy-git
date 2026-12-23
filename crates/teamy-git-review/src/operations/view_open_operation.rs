use super::FilesListOperation;
use super::OperationError;
use super::ViewOpenRequest;
use super::ViewShowReport;
use crate::domain::ChangedFile;
use crate::domain::DiffSettings;
use crate::domain::ExplorerLayout;
use crate::domain::ExplorerSort;
use crate::domain::GitFileMode;
use crate::domain::JarPair;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::store::CURRENT_SCHEMA_VERSION;
use crate::store::SessionStore;
use crate::store::StoredView;
use crate::store::ViewSplitRatios;
use chrono::Utc;

#[derive(Debug)]
pub struct ViewOpenOperation;
impl ViewOpenOperation {
    /// mdBook updates its table of contents alongside a chapter. Keep the
    /// explorer in Git order while opening a changed chapter first.
    fn initial_file(files: &[ChangedFile]) -> Option<&RepoRelativePath> {
        let first = files.first()?;
        let is_summary =
            |path: &RepoRelativePath| path.file_name().eq_ignore_ascii_case("SUMMARY.md");
        if is_summary(&first.path) {
            let prefix = first
                .path
                .as_str()
                .strip_suffix(first.path.file_name())
                .unwrap_or_default();
            if let Some(chapter) = files.iter().find(|file| {
                file.path.as_str().starts_with(prefix)
                    && !is_summary(&file.path)
                    && file.path.is_markdown()
                    && file.head_mode.is_some_and(GitFileMode::is_regular_file)
            }) {
                return Some(&chapter.path);
            }
        }
        Some(&first.path)
    }

    pub(super) fn initial(
        session_id: SessionId,
        view_id: ViewId,
        files: &[ChangedFile],
        jars: Option<&JarPair>,
    ) -> StoredView {
        let selected_file = jars
            .and_then(|jars| jars.initial_path.as_ref())
            .filter(|path| files.iter().any(|file| file.path == **path))
            .or_else(|| Self::initial_file(files))
            .cloned();
        let render_mode = if selected_file
            .as_ref()
            .is_some_and(RepoRelativePath::is_markdown)
        {
            RenderMode::RenderedMarkdown
        } else {
            RenderMode::PlainSource
        };
        StoredView {
            schema_version: CURRENT_SCHEMA_VERSION,
            session_id,
            view_id,
            revision: Revision::INITIAL,
            updated_at: Utc::now().to_rfc3339(),
            explorer_visible: true,
            drafts_visible: false,
            explorer_layout: ExplorerLayout::default(),
            explorer_sort: ExplorerSort::default(),
            explorer_hover_preview: false,
            diff: DiffSettings {
                context: jars.map(|_| 5),
                ..DiffSettings::default()
            },
            expanded_dirs: selected_file
                .as_ref()
                .map_or_else(Vec::new, RepoRelativePath::parent_dirs),
            open_tabs: selected_file.iter().cloned().collect(),
            preview_tab: None,
            selected_file,
            render_mode,
            scroll_anchor: None,
            explorer_anchor: None,
            split_ratios: ViewSplitRatios::default(),
        }
    }

    /// # Errors
    /// Propagates session, Git and view creation failures.
    pub fn execute(
        store: &SessionStore,
        request: ViewOpenRequest,
    ) -> Result<ViewShowReport, OperationError> {
        let session = store.load_session(&request.session_id)?;
        let (_, files) = FilesListOperation::changes(&session)?;
        let view = Self::initial(
            request.session_id,
            request.view_id,
            &files,
            session.source.jars.as_deref(),
        );
        store.create_view(&view)?;
        Ok(ViewShowReport::saved(session.revision, view))
    }
}

#[test]
fn markdown_chapter_opens_before_its_table_of_contents() {
    use crate::domain::FileChangeKind;
    let changed = |p: &str, head_mode: Option<GitFileMode>| ChangedFile {
        path: RepoRelativePath::parse(p).unwrap(),
        old_path: None,
        change_kind: if head_mode.is_some() {
            FileChangeKind::Modified
        } else {
            FileChangeKind::Deleted
        },
        base_mode: Some(GitFileMode::Regular),
        head_mode,
        base_blob_id: None,
        head_blob_id: None,
        added_lines: Vec::new(),
        deletions: Vec::new(),
    };
    let regular = Some(GitFileMode::Regular);
    let mut files = vec![
        changed("src/SUMMARY.md", regular),
        changed("src/deleted.md", None),
        changed("src/link.md", Some(GitFileMode::Symlink)),
        changed("tests/docs.md", regular),
    ];
    assert_eq!(
        ViewOpenOperation::initial_file(&files),
        Some(&files[0].path)
    );
    files.insert(3, changed("src/review/guide.md", regular));
    assert_eq!(
        ViewOpenOperation::initial_file(&files),
        Some(&files[3].path)
    );
    let ordinary = [
        changed("README.md", regular),
        changed("src/article.md", regular),
    ];
    assert_eq!(
        ViewOpenOperation::initial_file(&ordinary),
        Some(&ordinary[0].path)
    );
    assert_eq!(ViewOpenOperation::initial_file(&[]), None);
}
