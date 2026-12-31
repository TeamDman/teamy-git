//! Output-shape resolution (`--shape` / `--shape=<N>`) and domain-type catalogue
//! (`shape list` / `shape show <NAME>`) for `teamy-git`.

use crate::cli::cache::show::CacheShowArgs;
use crate::cli::cache::show::CacheShowReport;
use crate::cli::draft::create::DraftCreateArgs;
use crate::cli::draft::delete::DraftDeleteArgs;
use crate::cli::draft::export::DraftExportArgs;
use crate::cli::draft::export::DraftExportReceipt;
use crate::cli::draft::get::DraftGetArgs;
use crate::cli::draft::list::DraftListArgs;
use crate::cli::draft::update::DraftUpdateArgs;
use crate::cli::files::browse::FilesBrowseArgs;
use crate::cli::files::checks::FilesChecksArgs;
use crate::cli::files::definitions::FilesDefinitionsArgs;
use crate::cli::files::diff::FilesDiffArgs;
use crate::cli::files::links::FilesLinksArgs;
use crate::cli::files::list::FilesListArgs;
use crate::cli::files::path::FilesPathArgs;
use crate::cli::files::preview::FilesPreviewArgs;
use crate::cli::files::search::FilesSearchArgs;
use crate::cli::files::tree::FilesTreeArgs;
use crate::cli::files::variants::FilesVariantsArgs;
use crate::cli::gametest::discover::GametestDiscoverArgs;
use crate::cli::gametest::plan::GametestPlanArgs;
use crate::cli::gametest::run::GametestRunArgs;
use crate::cli::home::show::HomeShowArgs;
use crate::cli::home::show::HomeShowReport;
use crate::cli::hotkeys::actions::HotkeyActionsCatalog;
use crate::cli::hotkeys::actions::HotkeysActionsArgs;
use crate::cli::hotkeys::add::HotkeysAddArgs;
use crate::cli::hotkeys::defaults::HotkeysDefaultsArgs;
use crate::cli::hotkeys::list::HotkeysListArgs;
use crate::cli::hotkeys::overrides::HotkeysOverridesArgs;
use crate::cli::hotkeys::remove::HotkeysRemoveArgs;
use crate::cli::hotkeys::reset::HotkeysResetArgs;
use crate::cli::hotkeys::set::HotkeysSetArgs;
use crate::cli::hub::stars::list::HubStarsListArgs;
use crate::cli::hub::stars::refresh::HubStarsRefreshArgs;
use crate::cli::hub::user::set::HubUserSetArgs;
use crate::cli::hub::user::show::HubUserShowArgs;
use crate::cli::init::InitArgs;
use crate::cli::init::InitReport;
use crate::cli::locate::LocateArgs;
use crate::cli::recent_folders::add::RecentFoldersAddArgs;
use crate::cli::recent_folders::list::RecentFoldersListArgs;
use crate::cli::recent_folders::remove::RecentFoldersRemoveArgs;
use crate::cli::repo::browse::RepoBrowseArgs;
use crate::cli::repo::inspect::RepoInspectArgs;
use crate::cli::repo::list::RepoListArgs;
use crate::cli::repo::pulls::RepoPullsArgs;
use crate::cli::repos::activity::ReposActivityArgs;
use crate::cli::review::batch::ReviewBatchArgs;
use crate::cli::review::folders::ReviewFoldersArgs;
use crate::cli::review::github::ReviewGithubArgs;
use crate::cli::review::jars::ReviewJarsArgs;
use crate::cli::review::open::ReviewOpenArgs;
use crate::cli::review::pairs::ReviewPairsArgs;
use crate::cli::session::archive::SessionArchiveArgs;
use crate::cli::session::compare::SessionCompareArgs;
use crate::cli::session::list::SessionListArgs;
use crate::cli::session::mark::SessionMarkArgs;
use crate::cli::session::methods::SessionMethodsArgs;
use crate::cli::session::show::SessionShowArgs;
use crate::cli::session::update_comparison::SessionUpdateComparisonArgs;
use crate::cli::source::propose::SourceProposeArgs;
use crate::cli::view::diff::set::ViewDiffSetArgs;
use crate::cli::view::drafts::set::ViewDraftsSetArgs;
use crate::cli::view::explorer::rows::ViewExplorerRowsArgs;
use crate::cli::view::explorer::scroll::ViewExplorerScrollArgs;
use crate::cli::view::explorer::set::ViewExplorerSetArgs;
use crate::cli::view::layout::set::ViewLayoutSetArgs;
use crate::cli::view::open::ViewOpenArgs;
use crate::cli::view::render_mode::set::ViewRenderModeSetArgs;
use crate::cli::view::select_file::ViewSelectFileArgs;
use crate::cli::view::show::ViewShowArgs;
use crate::cli::view::tab::ViewTabArgs;
use crate::cli::window::attach::WindowAttachArgs;
use crate::cli::window::browse::WindowBrowseArgs;
use crate::cli::window::capture::WindowCaptureArgs;
use crate::cli::window::checks::WindowChecksArgs;
use crate::cli::window::choices::WindowChoicesArgs;
use crate::cli::window::class::WindowClassArgs;
use crate::cli::window::close::WindowCloseArgs;
use crate::cli::window::commands::WindowCommandsArgs;
use crate::cli::window::comment::WindowCommentArgs;
use crate::cli::window::compare::WindowCompareArgs;
use crate::cli::window::compare_methods::WindowCompareMethodsArgs;
use crate::cli::window::definition::WindowDefinitionArgs;
use crate::cli::window::diff::expand::WindowDiffExpandArgs;
use crate::cli::window::diff::set::WindowDiffSetArgs;
use crate::cli::window::drafts::set::WindowDraftsSetArgs;
use crate::cli::window::editor::WindowEditorArgs;
use crate::cli::window::explorer::focus::WindowExplorerFocusArgs;
use crate::cli::window::explorer::rows::WindowExplorerRowsArgs;
use crate::cli::window::explorer::scroll::WindowExplorerScrollArgs;
use crate::cli::window::explorer::set::WindowExplorerSetArgs;
use crate::cli::window::export::WindowExportArgs;
use crate::cli::window::filter::WindowFilterArgs;
use crate::cli::window::find::WindowFindArgs;
use crate::cli::window::jump::WindowJumpArgs;
use crate::cli::window::launcher::WindowLauncherArgs;
use crate::cli::window::layout::set::WindowLayoutSetArgs;
use crate::cli::window::links::WindowLinksArgs;
use crate::cli::window::list::WindowListArgs;
use crate::cli::window::mark::WindowMarkArgs;
use crate::cli::window::methods::WindowMethodsArgs;
use crate::cli::window::navigate::WindowNavigateArgs;
use crate::cli::window::preview::WindowPreviewArgs;
use crate::cli::window::rails::WindowRailsArgs;
use crate::cli::window::reload::WindowReloadArgs;
use crate::cli::window::render_mode::set::WindowRenderModeSetArgs;
use crate::cli::window::resize::WindowResizeArgs;
use crate::cli::window::revisions::WindowRevisionsArgs;
use crate::cli::window::search::WindowSearchArgs;
use crate::cli::window::select_file::WindowSelectFileArgs;
use crate::cli::window::show::WindowShowArgs;
use crate::cli::window::step::WindowStepArgs;
use crate::cli::window::submit::WindowSubmitArgs;
use crate::cli::window::tab::WindowTabArgs;
use crate::cli::window::variants::WindowVariantsArgs;
use crate::cli::workspace::add::WorkspaceAddArgs;
use crate::cli::workspace::list::WorkspaceListArgs;
use crate::cli::workspace::remove::WorkspaceRemoveArgs;
use crate::cli::zoom::get::ZoomGetArgs;
use crate::cli::zoom::r#in::ZoomInArgs;
use crate::cli::zoom::out::ZoomOutArgs;
use crate::cli::zoom::reset::ZoomResetArgs;
use crate::cli::zoom::set::ZoomSetArgs;
use crate::domain::BlobId;
use crate::domain::ByteRange;
use crate::domain::ChangedFile;
use crate::domain::CheckoutKind;
use crate::domain::ClassDisplay;
use crate::domain::ComparisonIdentity;
use crate::domain::DiffLayout;
use crate::domain::DiffLine;
use crate::domain::DiffRow;
use crate::domain::DiffSettings;
use crate::domain::DiffSide;
use crate::domain::DraftId;
use crate::domain::DraftStaleness;
use crate::domain::EolMode;
use crate::domain::ExplorerLayout;
use crate::domain::ExplorerSort;
use crate::domain::FileChangeKind;
use crate::domain::FileFilter;
use crate::domain::GitObjectId;
use crate::domain::JarPair;
use crate::domain::LineRange;
use crate::domain::RenderMode;
use crate::domain::RepoDirtySummary;
use crate::domain::RepoRelativePath;
use crate::domain::RepoSyncStatus;
use crate::domain::ReviewAnchor;
use crate::domain::ReviewSource;
use crate::domain::ReviewStatus;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::domain::ViewId;
use crate::domain::WindowId;
use crate::domain::WordWrap;
use crate::operations::ChangedFileReport;
use crate::operations::CheckSummary;
use crate::operations::CloneLocationProposal;
use crate::operations::CommitSummary;
use crate::operations::ComparedMethod;
use crate::operations::ComparedPath;
use crate::operations::ComparedSession;
use crate::operations::DefinitionMatch;
use crate::operations::DefinitionRecommendation;
use crate::operations::DraftCreateReport;
use crate::operations::DraftDeleteReport;
use crate::operations::DraftDetail;
use crate::operations::DraftExportReport;
use crate::operations::DraftListReport;
use crate::operations::DraftSummary;
use crate::operations::DraftUpdateReport;
use crate::operations::ExplorerRow;
use crate::operations::ExplorerRowsReport;
use crate::operations::FilesBrowseReport;
use crate::operations::FilesChecksReport;
use crate::operations::FilesDefinitionsReport;
use crate::operations::FilesDiffReport;
use crate::operations::FilesLinksReport;
use crate::operations::FilesListReport;
use crate::operations::FilesPreviewReport;
use crate::operations::FilesSearchReport;
use crate::operations::FilesTreeReport;
use crate::operations::FilesVariantsReport;
use crate::operations::FolderEntry;
use crate::operations::LinkCheck;
use crate::operations::LinkStatus;
use crate::operations::LinkValidation;
use crate::operations::MatchedFolder;
use crate::operations::RepoActivityDiscoverySource;
use crate::operations::RepoActivityEntry;
use crate::operations::RepoBrowseReport;
use crate::operations::RepoInspectReport;
use crate::operations::ReposActivityReport;
use crate::operations::ReviewBatchEntry;
use crate::operations::ReviewBatchReport;
use crate::operations::ReviewCheck;
use crate::operations::ReviewFilePath;
use crate::operations::ReviewOpenReport;
use crate::operations::ReviewPairsReport;
use crate::operations::SearchMatch;
use crate::operations::SessionCompareReport;
use crate::operations::SessionListEntry;
use crate::operations::SessionListReport;
use crate::operations::SessionMarkReport;
use crate::operations::SessionMethodsReport;
use crate::operations::SessionShowReport;
use crate::operations::TreeEntry;
use crate::operations::TreeRow;
use crate::operations::VariantSummary;
use crate::operations::ViewShowReport;
use crate::store::ScrollAnchor;
use crate::store::StoredDraft;
use crate::store::StoredSession;
use crate::store::StoredView;
use crate::store::StoredWorkspace;
use crate::store::ViewSplitRatios;
use crate::window_ipc::BatchProgress;
use crate::window_ipc::BrowseSnapshot;
use crate::window_ipc::CheckPickerSnapshot;
use crate::window_ipc::ChoiceSnapshot;
use crate::window_ipc::CommandPaletteSnapshot;
use crate::window_ipc::CompareMethodsSnapshot;
use crate::window_ipc::ComparePickerSnapshot;
use crate::window_ipc::DefinitionPickerSnapshot;
use crate::window_ipc::ExportSnapshot;
use crate::window_ipc::FindSnapshot;
use crate::window_ipc::LinkPickerSnapshot;
use crate::window_ipc::LinkValidationSnapshot;
use crate::window_ipc::LiveEditorSnapshot;
use crate::window_ipc::LiveWindowSnapshot;
use crate::window_ipc::MarkdownSnapshot;
use crate::window_ipc::MethodPickerSnapshot;
use crate::window_ipc::PreviewSnapshot;
use crate::window_ipc::ReviewIdentity;
use crate::window_ipc::ReviewProgress;
use crate::window_ipc::RevisionPickerSnapshot;
use crate::window_ipc::SearchPickerSnapshot;
use crate::window_ipc::SfmDefinitionSnapshot;
use crate::window_ipc::VariantSnapshot;
use crate::window_ipc::WindowCaptureReport;
use crate::window_ipc::WindowDisplay;
use crate::window_ipc::WindowListEntry;
use crate::window_ipc::WindowListReport;
use crate::window_ipc::WindowState;
use facet::Facet;
use facet::Shape;
use figue::ShapeConfigBuilder;
use figue::ShapeEntry;
use teamy_git_checks::ReviewTopic;
use teamy_git_github::PullDetails;
use teamy_git_github::PullSummary;
use teamy_git_github::stars::HubUser;
use teamy_git_github::stars::HubUserSource;
use teamy_git_github::stars::RefreshReceipt;
use teamy_git_github::stars::RefreshStatus;
use teamy_git_github::stars::StarList;
use teamy_git_github::stars::StarRecord;
use teamy_git_github::stars::StarTime;
use teamy_git_github::stars::StarUser;
use teamy_git_projects::CargoCacheKind;
use teamy_git_projects::Catalogue;
use teamy_git_projects::CatalogueCoverage;
use teamy_git_projects::CatalogueEntry;
use teamy_git_projects::CatalogueProvenance;
use teamy_git_projects::DiscoveredProject;
use teamy_git_projects::GitTopology;
use teamy_git_projects::MarkerEvidence;
use teamy_git_projects::MarkerKind;
use teamy_git_review::content_zoom::ContentZoom;
use teamy_git_review::hotkeys::ActionInfo;
use teamy_git_review::hotkeys::HotkeyFile;
use teamy_git_review::hotkeys::HotkeyReport;
use teamy_git_review::test_run::GameTestKeepOpen;
use teamy_git_review::test_run::GameTestRunnerMode;
use teamy_git_review::test_run::ReviewedRevision;
use teamy_git_review::test_run::TestCase;
use teamy_git_review::test_run::TestDiscovery;
use teamy_git_review::test_run::TestInvocation;
use teamy_git_review::test_run::TestOutcome;
use teamy_git_review::test_run::TestOutputLine;
use teamy_git_review::test_run::TestOutputStream;
use teamy_git_review::test_run::TestPlan;
use teamy_git_review::test_run::TestReceipt;

/// Wire per-command `--shape` inspection and the top-level `shape` catalogue
/// (`shape list`, `shape show <NAME>`) into Figue's configuration builder.
#[must_use]
pub fn configure_shapes(builder: ShapeConfigBuilder) -> ShapeConfigBuilder {
    builder
        .resolver(resolve_command_output_shape)
        .catalogue(domain_shapes)
}

const COMMAND_OUTPUT_SHAPES: &[(&Shape, &Shape)] = &[
    // cache
    (CacheShowArgs::SHAPE, CacheShowReport::SHAPE),
    // draft
    (DraftCreateArgs::SHAPE, DraftCreateReport::SHAPE),
    (DraftDeleteArgs::SHAPE, DraftDeleteReport::SHAPE),
    (DraftExportArgs::SHAPE, DraftExportReport::SHAPE),
    (DraftGetArgs::SHAPE, DraftDetail::SHAPE),
    (DraftListArgs::SHAPE, DraftListReport::SHAPE),
    (DraftUpdateArgs::SHAPE, DraftUpdateReport::SHAPE),
    // files
    (FilesBrowseArgs::SHAPE, FilesBrowseReport::SHAPE),
    (FilesChecksArgs::SHAPE, FilesChecksReport::SHAPE),
    (FilesDefinitionsArgs::SHAPE, FilesDefinitionsReport::SHAPE),
    (FilesDiffArgs::SHAPE, FilesDiffReport::SHAPE),
    (FilesLinksArgs::SHAPE, FilesLinksReport::SHAPE),
    (FilesListArgs::SHAPE, FilesListReport::SHAPE),
    (FilesPathArgs::SHAPE, ReviewFilePath::SHAPE),
    (FilesPreviewArgs::SHAPE, FilesPreviewReport::SHAPE),
    (FilesSearchArgs::SHAPE, FilesSearchReport::SHAPE),
    (FilesTreeArgs::SHAPE, FilesTreeReport::SHAPE),
    (FilesVariantsArgs::SHAPE, FilesVariantsReport::SHAPE),
    // gametest
    (GametestDiscoverArgs::SHAPE, TestDiscovery::SHAPE),
    (GametestPlanArgs::SHAPE, TestPlan::SHAPE),
    (GametestRunArgs::SHAPE, TestReceipt::SHAPE),
    // home
    (HomeShowArgs::SHAPE, HomeShowReport::SHAPE),
    // hotkeys
    (HotkeysActionsArgs::SHAPE, HotkeyActionsCatalog::SHAPE),
    (HotkeysAddArgs::SHAPE, HotkeyReport::SHAPE),
    (HotkeysDefaultsArgs::SHAPE, <Vec<ActionInfo>>::SHAPE),
    (HotkeysListArgs::SHAPE, HotkeyReport::SHAPE),
    (HotkeysOverridesArgs::SHAPE, HotkeyFile::SHAPE),
    (HotkeysRemoveArgs::SHAPE, HotkeyReport::SHAPE),
    (HotkeysResetArgs::SHAPE, HotkeyReport::SHAPE),
    (HotkeysSetArgs::SHAPE, HotkeyReport::SHAPE),
    // hub user and stars
    (HubUserSetArgs::SHAPE, HubUser::SHAPE),
    (HubUserShowArgs::SHAPE, HubUser::SHAPE),
    (HubStarsListArgs::SHAPE, StarList::SHAPE),
    (HubStarsRefreshArgs::SHAPE, RefreshReceipt::SHAPE),
    // init
    (InitArgs::SHAPE, InitReport::SHAPE),
    // locate
    (LocateArgs::SHAPE, <Vec<DiscoveredProject>>::SHAPE),
    // recent-folders
    (RecentFoldersAddArgs::SHAPE, <Vec<String>>::SHAPE),
    (RecentFoldersListArgs::SHAPE, <Vec<String>>::SHAPE),
    (RecentFoldersRemoveArgs::SHAPE, <Vec<String>>::SHAPE),
    // repo
    (RepoBrowseArgs::SHAPE, RepoBrowseReport::SHAPE),
    (RepoInspectArgs::SHAPE, RepoInspectReport::SHAPE),
    (RepoListArgs::SHAPE, <Vec<String>>::SHAPE),
    (RepoPullsArgs::SHAPE, <Vec<PullSummary>>::SHAPE),
    // repos
    (ReposActivityArgs::SHAPE, ReposActivityReport::SHAPE),
    // review
    (ReviewBatchArgs::SHAPE, ReviewBatchReport::SHAPE),
    (ReviewFoldersArgs::SHAPE, ReviewOpenReport::SHAPE),
    (ReviewGithubArgs::SHAPE, ReviewOpenReport::SHAPE),
    (ReviewJarsArgs::SHAPE, ReviewOpenReport::SHAPE),
    (ReviewOpenArgs::SHAPE, ReviewOpenReport::SHAPE),
    (ReviewPairsArgs::SHAPE, ReviewPairsReport::SHAPE),
    // session
    (SessionArchiveArgs::SHAPE, StoredWorkspace::SHAPE),
    (SessionCompareArgs::SHAPE, SessionCompareReport::SHAPE),
    (SessionListArgs::SHAPE, SessionListReport::SHAPE),
    (SessionMarkArgs::SHAPE, SessionMarkReport::SHAPE),
    (SessionMethodsArgs::SHAPE, SessionMethodsReport::SHAPE),
    (SessionShowArgs::SHAPE, SessionShowReport::SHAPE),
    (SessionUpdateComparisonArgs::SHAPE, SessionShowReport::SHAPE),
    // source
    (SourceProposeArgs::SHAPE, CloneLocationProposal::SHAPE),
    // view
    (ViewDiffSetArgs::SHAPE, ViewShowReport::SHAPE),
    (ViewDraftsSetArgs::SHAPE, ViewShowReport::SHAPE),
    (ViewExplorerRowsArgs::SHAPE, ExplorerRowsReport::SHAPE),
    (ViewExplorerScrollArgs::SHAPE, ViewShowReport::SHAPE),
    (ViewExplorerSetArgs::SHAPE, ViewShowReport::SHAPE),
    (ViewLayoutSetArgs::SHAPE, ViewShowReport::SHAPE),
    (ViewOpenArgs::SHAPE, ViewShowReport::SHAPE),
    (ViewRenderModeSetArgs::SHAPE, ViewShowReport::SHAPE),
    (ViewSelectFileArgs::SHAPE, ViewShowReport::SHAPE),
    (ViewShowArgs::SHAPE, ViewShowReport::SHAPE),
    (ViewTabArgs::SHAPE, ViewShowReport::SHAPE),
    // window
    (WindowAttachArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowBrowseArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowCaptureArgs::SHAPE, WindowCaptureReport::SHAPE),
    (WindowChecksArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowChoicesArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowClassArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowCloseArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowCommandsArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowCommentArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowCompareArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowCompareMethodsArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowDefinitionArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowDiffExpandArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowDiffSetArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowDraftsSetArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowEditorArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowExplorerFocusArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowExplorerRowsArgs::SHAPE, ExplorerRowsReport::SHAPE),
    (WindowExplorerScrollArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowExplorerSetArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowExportArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowFilterArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowFindArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowJumpArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowLauncherArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowLayoutSetArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowLinksArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowListArgs::SHAPE, WindowListReport::SHAPE),
    (WindowMarkArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowMethodsArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowNavigateArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowPreviewArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowRailsArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowReloadArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowRenderModeSetArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowResizeArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowRevisionsArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowSearchArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowSelectFileArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowShowArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowStepArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowSubmitArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowTabArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    (WindowVariantsArgs::SHAPE, LiveWindowSnapshot::SHAPE),
    // workspace
    (WorkspaceAddArgs::SHAPE, StoredWorkspace::SHAPE),
    (WorkspaceListArgs::SHAPE, StoredWorkspace::SHAPE),
    (WorkspaceRemoveArgs::SHAPE, StoredWorkspace::SHAPE),
    // zoom
    (ZoomGetArgs::SHAPE, ContentZoom::SHAPE),
    (ZoomInArgs::SHAPE, ContentZoom::SHAPE),
    (ZoomOutArgs::SHAPE, ContentZoom::SHAPE),
    (ZoomResetArgs::SHAPE, ContentZoom::SHAPE),
    (ZoomSetArgs::SHAPE, ContentZoom::SHAPE),
];

const DOMAIN_SHAPES: &[&Shape] = &[
    // Alternate command outputs
    DraftExportReceipt::SHAPE,
    Catalogue::SHAPE,
    PullDetails::SHAPE,
    // Core review domain identifiers and values
    SessionId::SHAPE,
    ViewId::SHAPE,
    WindowId::SHAPE,
    DraftId::SHAPE,
    Revision::SHAPE,
    BlobId::SHAPE,
    GitObjectId::SHAPE,
    RepoRelativePath::SHAPE,
    ByteRange::SHAPE,
    LineRange::SHAPE,
    ComparisonIdentity::SHAPE,
    ReviewSource::SHAPE,
    ReviewStatus::SHAPE,
    RenderMode::SHAPE,
    DiffSide::SHAPE,
    DiffLayout::SHAPE,
    DiffSettings::SHAPE,
    DiffLine::SHAPE,
    DiffRow::SHAPE,
    ChangedFile::SHAPE,
    FileChangeKind::SHAPE,
    DraftStaleness::SHAPE,
    ReviewAnchor::SHAPE,
    StateProvenance::SHAPE,
    ExplorerLayout::SHAPE,
    ExplorerSort::SHAPE,
    EolMode::SHAPE,
    WordWrap::SHAPE,
    FileFilter::SHAPE,
    ClassDisplay::SHAPE,
    JarPair::SHAPE,
    CheckoutKind::SHAPE,
    RepoDirtySummary::SHAPE,
    RepoSyncStatus::SHAPE,
    // Nested report and row models
    RepoActivityEntry::SHAPE,
    RepoActivityDiscoverySource::SHAPE,
    ChangedFileReport::SHAPE,
    DraftSummary::SHAPE,
    SessionListEntry::SHAPE,
    FolderEntry::SHAPE,
    CommitSummary::SHAPE,
    MatchedFolder::SHAPE,
    ReviewBatchEntry::SHAPE,
    DefinitionMatch::SHAPE,
    DefinitionRecommendation::SHAPE,
    ReviewCheck::SHAPE,
    CheckSummary::SHAPE,
    ReviewTopic::SHAPE,
    SearchMatch::SHAPE,
    LinkCheck::SHAPE,
    LinkStatus::SHAPE,
    LinkValidation::SHAPE,
    ExplorerRow::SHAPE,
    TreeEntry::SHAPE,
    TreeRow::SHAPE,
    ComparedPath::SHAPE,
    ComparedSession::SHAPE,
    ComparedMethod::SHAPE,
    VariantSummary::SHAPE,
    // GameTest models
    TestCase::SHAPE,
    TestInvocation::SHAPE,
    TestOutcome::SHAPE,
    TestOutputLine::SHAPE,
    TestOutputStream::SHAPE,
    GameTestRunnerMode::SHAPE,
    GameTestKeepOpen::SHAPE,
    ReviewedRevision::SHAPE,
    // Local project discovery models
    CatalogueEntry::SHAPE,
    CatalogueCoverage::SHAPE,
    CatalogueProvenance::SHAPE,
    GitTopology::SHAPE,
    MarkerEvidence::SHAPE,
    MarkerKind::SHAPE,
    CargoCacheKind::SHAPE,
    // GitHub stars models
    HubUserSource::SHAPE,
    StarRecord::SHAPE,
    RefreshStatus::SHAPE,
    StarTime::SHAPE,
    StarUser::SHAPE,
    // Window IPC snapshots
    WindowListEntry::SHAPE,
    WindowState::SHAPE,
    WindowDisplay::SHAPE,
    ReviewIdentity::SHAPE,
    ReviewProgress::SHAPE,
    BatchProgress::SHAPE,
    BrowseSnapshot::SHAPE,
    CheckPickerSnapshot::SHAPE,
    ChoiceSnapshot::SHAPE,
    CommandPaletteSnapshot::SHAPE,
    CompareMethodsSnapshot::SHAPE,
    ComparePickerSnapshot::SHAPE,
    DefinitionPickerSnapshot::SHAPE,
    ExportSnapshot::SHAPE,
    FindSnapshot::SHAPE,
    LinkPickerSnapshot::SHAPE,
    LinkValidationSnapshot::SHAPE,
    LiveEditorSnapshot::SHAPE,
    MarkdownSnapshot::SHAPE,
    MethodPickerSnapshot::SHAPE,
    PreviewSnapshot::SHAPE,
    RevisionPickerSnapshot::SHAPE,
    SearchPickerSnapshot::SHAPE,
    SfmDefinitionSnapshot::SHAPE,
    VariantSnapshot::SHAPE,
    // Persisted store records
    StoredSession::SHAPE,
    StoredView::SHAPE,
    StoredDraft::SHAPE,
    ViewSplitRatios::SHAPE,
    ScrollAnchor::SHAPE,
];

/// Resolve a leaf CLI command's input [`Shape`] to the Facet [`Shape`] it emits.
///
/// Command groups and side-effect-only commands (`gui`, `review gui`, `serve`,
/// `cache clean`, `cache open`, `home open`) return `None`.
#[must_use]
pub fn resolve_command_output_shape(command_shape: &'static Shape) -> Option<&'static Shape> {
    COMMAND_OUTPUT_SHAPES
        .iter()
        .find(|(input, _)| input.id == command_shape.id)
        .map(|(_, output)| *output)
}

/// Domain types registered for `teamy-git shape list` and `teamy-git shape show <NAME>`.
///
/// Command output shapes resolved through [`resolve_command_output_shape`] are
/// included automatically by Figue; this catalogue adds alternate output shapes
/// (such as `DraftExportReceipt`, `Catalogue`, and `PullDetails`) plus the
/// nested domain, report, and snapshot types that compose them.
#[must_use]
pub fn domain_shapes() -> Vec<ShapeEntry> {
    DOMAIN_SHAPES
        .iter()
        .copied()
        .map(ShapeEntry::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use crate::cli::cache::clean::CacheCleanArgs;
    use crate::cli::cache::open::CacheOpenArgs;
    use crate::cli::gui::GuiArgs;
    use crate::cli::home::open::HomeOpenArgs;
    use crate::cli::review::gui::ReviewGuiArgs;
    use crate::cli::serve::ServeArgs;
    use figue::Driver;
    use figue::DriverError;
    use std::collections::HashMap;

    const NO_OUTPUT_SHAPE_COMMANDS: &[&Shape] = &[
        CacheCleanArgs::SHAPE,
        CacheOpenArgs::SHAPE,
        GuiArgs::SHAPE,
        HomeOpenArgs::SHAPE,
        ReviewGuiArgs::SHAPE,
        ServeArgs::SHAPE,
    ];

    fn run_shape(args: &[&str]) -> String {
        let config = Cli::config_from_args(args, "0.1.0-test".to_owned(), "0000000");
        match Driver::new(config).run().into_result() {
            Err(DriverError::Shape { text }) => text,
            other => panic!("expected DriverError::Shape for {args:?}, got {other:?}"),
        }
    }

    #[test]
    fn every_leaf_cli_command_is_accounted_for() {
        let config = Cli::config_from_args([] as [&str; 0], "0.1.0-test".to_owned(), "0000000");
        let mut missing = Vec::new();
        let mut resolved_count = 0usize;
        let mut stack = vec![(Vec::<String>::new(), config.schema.args())];

        while let Some((prefix, level)) = stack.pop() {
            for sub in level.subcommands().values() {
                let mut path = prefix.clone();
                path.push(sub.cli_name().to_owned());
                if sub.args().has_subcommands() {
                    stack.push((path, sub.args()));
                } else {
                    let payload = sub.payload_shape();
                    let resolved = resolve_command_output_shape(payload);
                    let intentionally_none = NO_OUTPUT_SHAPE_COMMANDS
                        .iter()
                        .any(|shape| shape.id == payload.id);
                    assert!(
                        !(resolved.is_some() && intentionally_none),
                        "leaf command `{}` is both resolved and marked no-output",
                        path.join(" ")
                    );
                    if resolved.is_some() {
                        resolved_count += 1;
                    } else if !intentionally_none {
                        missing.push(format!("{} ({})", path.join(" "), payload.type_identifier));
                    }
                }
            }
        }

        assert!(
            missing.is_empty(),
            "leaf CLI commands missing from resolve_command_output_shape:\n{}",
            missing.join("\n")
        );
        assert!(
            resolved_count >= 100,
            "unexpectedly few resolved leaves: {resolved_count}"
        );
    }

    #[test]
    fn command_shape_flag_works_without_required_args() {
        let depth_default = run_shape(&["gametest", "run", "--shape"]);
        assert!(
            depth_default.contains("TestReceipt (struct)"),
            "{depth_default}"
        );
        assert!(
            depth_default.contains("invocation: TestInvocation"),
            "{depth_default}"
        );
        assert!(
            depth_default.contains("TestOutcome (enum)"),
            "{depth_default}"
        );

        let depth_three = run_shape(&["gametest", "run", "--shape=3"]);
        assert!(
            depth_three.contains("TestReceipt (struct)"),
            "{depth_three}"
        );
        assert!(
            depth_three.contains("TestOutputStream (enum)"),
            "{depth_three}"
        );

        let activity = run_shape(&["repos", "activity", "--shape"]);
        assert!(
            activity.contains("ReposActivityReport (struct)"),
            "{activity}"
        );
        assert!(
            activity.contains("RepoActivityEntry (struct)"),
            "{activity}"
        );

        let locate = run_shape(&["locate", "--shape"]);
        assert!(locate.contains("Vec<DiscoveredProject> (list)"), "{locate}");
        assert!(locate.contains("DiscoveredProject (struct)"), "{locate}");

        let group = run_shape(&["gametest", "--shape"]);
        assert!(group.contains("is a command group"), "{group}");
        assert!(group.contains("discover"), "{group}");
        assert!(group.contains("plan"), "{group}");
        assert!(group.contains("run"), "{group}");

        let gui = run_shape(&["gui", "--shape"]);
        assert!(gui.contains("does not declare an output shape"), "{gui}");
    }

    #[test]
    fn top_level_shape_list_and_show_enumerate_domain() {
        let list = run_shape(&["shape", "list"]);
        for expected in [
            "TestReceipt (struct)",
            "ReposActivityReport (struct)",
            "RepoActivityEntry (struct)",
            "LiveWindowSnapshot (struct)",
            "ReviewOpenReport (struct)",
            "DraftExportReceipt (struct)",
            "Catalogue (struct)",
            "PullDetails (struct)",
        ] {
            assert!(list.contains(expected), "missing `{expected}` in:\n{list}");
        }

        let filtered = run_shape(&["shape", "list", "activity"]);
        assert!(filtered.contains("ReposActivityReport"), "{filtered}");
        assert!(filtered.contains("RepoActivityEntry"), "{filtered}");
        assert!(!filtered.contains("TestReceipt"), "{filtered}");

        let receipt = run_shape(&["shape", "show", "TestReceipt"]);
        assert!(receipt.contains("TestReceipt (struct)"), "{receipt}");
        assert!(receipt.contains("status: TestOutcome"), "{receipt}");

        let entry = run_shape(&["shape", "show", "RepoActivityEntry"]);
        assert!(entry.contains("RepoActivityEntry (struct)"), "{entry}");
        assert!(entry.contains("sync: RepoSyncStatus"), "{entry}");
        assert!(entry.contains("dirty: RepoDirtySummary"), "{entry}");
    }

    #[test]
    fn domain_shapes_have_unique_short_names() {
        let mut counts: HashMap<String, Vec<Option<String>>> = HashMap::new();
        for entry in domain_shapes() {
            counts
                .entry(entry.name)
                .or_default()
                .push(entry.qualified_name);
        }
        let duplicates: Vec<String> = counts
            .into_iter()
            .filter(|(_, names)| names.len() > 1)
            .map(|(short, names)| format!("{short}: {names:?}"))
            .collect();
        assert!(
            duplicates.is_empty(),
            "duplicate short names in domain_shapes:\n{}",
            duplicates.join("\n")
        );
    }
}
