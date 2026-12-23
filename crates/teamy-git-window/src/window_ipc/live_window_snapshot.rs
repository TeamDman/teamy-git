use super::BatchProgress;
use super::BrowseSnapshot;
use super::CheckPickerSnapshot;
use super::ChoiceSnapshot;
use super::CommandPaletteSnapshot;
use super::CommitFormSnapshot;
use super::ComparePickerSnapshot;
use super::DefinitionPickerSnapshot;
use super::ExportSnapshot;
use super::FindSnapshot;
use super::LiveEditorSnapshot;
use super::MarkdownSnapshot;
use super::MethodPickerSnapshot;
use super::PathFormSnapshot;
use super::PreviewSnapshot;
use super::ReviewProgress;
use super::RevisionPickerSnapshot;
use super::SearchPickerSnapshot;
use super::WindowDisplay;
use super::WindowState;
use crate::domain::ClassSelection;
use crate::domain::DiffSettings;
use crate::domain::ExplorerAnchor;
use crate::domain::ExplorerLayout;
use crate::domain::ExplorerSort;
use crate::domain::FileFilter;
use crate::domain::FolderRevision;
use crate::domain::JarChange;
use crate::domain::JarCounts;
use crate::domain::JavaSourceStatus;
use crate::domain::LauncherMode;
use crate::domain::LauncherPicker;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::SourcePosition;
use crate::domain::StateProvenance;
use crate::domain::WindowId;
use crate::operations::ContentCounts;
use facet::Facet;
use teamy_git_review::store::ViewSplitRatios;

#[derive(Clone, Debug, Facet, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Wire snapshot reports independent live UI visibility and hover flags"
)]
pub struct LiveWindowSnapshot {
    pub window_id: WindowId,
    #[facet(default)]
    pub display: WindowDisplay,
    pub pid: u32,
    #[facet(flatten)]
    pub state: WindowState,
    pub provenance: StateProvenance,
    #[facet(default)]
    pub command_palette: Option<CommandPaletteSnapshot>,
    #[facet(default)]
    pub pending_operation: Option<String>,
    pub launcher_mode: Option<LauncherMode>,
    pub launcher_picker: Option<LauncherPicker>,
    #[facet(default, skip_serializing_if=Option::is_none)]
    pub commit_form: Option<Box<CommitFormSnapshot>>,
    #[facet(default, skip_serializing_if=Option::is_none)]
    pub revision_picker: Option<Box<RevisionPickerSnapshot>>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub choices: Option<Box<ChoiceSnapshot>>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub path_form: Option<Box<PathFormSnapshot>>,
    #[facet(default)]
    pub workspace_root_count: usize,
    #[facet(default)]
    pub matching_repositories: Option<usize>,
    #[facet(default)]
    pub matching_pull_requests: Option<usize>,
    #[facet(default)]
    pub matching_folder_pairs: Option<usize>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub matching_jars: Option<usize>,
    #[facet(default)]
    pub folder_pair: Option<String>,
    #[facet(default)]
    pub folder_batch: Vec<String>,
    #[facet(default)]
    pub folder_base_commit: Option<String>,
    #[facet(default)]
    pub folder_base_prefix: Option<String>,
    #[facet(default)]
    pub folder_tag_prefix: Option<String>,
    #[facet(default)]
    pub folder_prefix: Option<String>,
    #[facet(default)]
    pub folder_tag_pins: Vec<FolderRevision>,
    #[facet(default)]
    pub batch_progress: Option<BatchProgress>,
    pub explorer_visible: bool,
    #[facet(default)]
    pub explorer_layout: Option<ExplorerLayout>,
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub explorer_sort: Option<ExplorerSort>,
    #[facet(default)]
    pub explorer_hover_preview: bool,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub explorer_anchor: Option<ExplorerAnchor>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub explorer_focus: Option<ExplorerAnchor>,
    #[facet(default)]
    pub expanded_dirs: Vec<RepoRelativePath>,
    #[facet(default)]
    pub visible_tree_rows: Option<usize>,
    pub drafts_visible: bool,
    #[facet(default)]
    pub split_ratios: Option<ViewSplitRatios>,
    pub file_filter: Option<FileFilter>,
    pub matching_files: usize,
    #[facet(default)]
    pub content_counts: Option<ContentCounts>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jar_counts: Option<JarCounts>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jar: Option<JarChange>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub class_selection: Option<ClassSelection>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub java_source: Option<Box<JavaSourceStatus>>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub method_picker: Option<Box<MethodPickerSnapshot>>,
    #[facet(default)]
    pub progress: Option<ReviewProgress>,
    #[facet(default)]
    pub definition_picker: Option<DefinitionPickerSnapshot>,
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub sfm_definition: Option<super::SfmDefinitionSnapshot>,
    #[facet(default)]
    pub check_picker: Option<CheckPickerSnapshot>,
    #[facet(default)]
    pub compare_picker: Option<ComparePickerSnapshot>,
    #[facet(default)]
    pub search_picker: Option<SearchPickerSnapshot>,
    #[facet(default)]
    pub markdown: Option<Box<MarkdownSnapshot>>,
    #[facet(default)]
    pub preview: Option<Box<PreviewSnapshot>>,
    #[facet(default)]
    pub export: Option<ExportSnapshot>,
    #[facet(default)]
    pub browser: Option<Box<BrowseSnapshot>>,
    pub selected_file: Option<RepoRelativePath>,
    pub open_tabs: Vec<RepoRelativePath>,
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub preview_tab: Option<RepoRelativePath>,
    #[facet(default)]
    pub back_count: usize,
    #[facet(default)]
    pub forward_count: usize,
    pub render_mode: Option<RenderMode>,
    #[facet(default)]
    pub source_position: Option<SourcePosition>,
    #[facet(default)]
    pub diff: Option<DiffSettings>,
    #[facet(default)]
    pub displayed_source_rows: Option<usize>,
    #[facet(default)]
    pub hidden_context_lines: Option<usize>,
    #[facet(default)]
    pub find: Option<FindSnapshot>,
    pub viewport_width_px: u32,
    pub viewport_height_px: u32,
    pub pixels_per_point: f32,
    pub dirty_draft_editor: bool,
    #[facet(default)]
    pub editor: Option<LiveEditorSnapshot>,
}
