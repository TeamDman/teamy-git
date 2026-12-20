use super::ReferenceViewer;
use super::Screen;
use crate::domain::BlobId;
use crate::domain::DiffSide;
use crate::domain::GitObjectId;
use crate::domain::LineRange;
use crate::domain::Revision;
use crate::operations::DefinitionMatch;
use crate::operations::FilesDefinitionsReport;
use crate::operations::FilesPreviewOperation;
use crate::operations::FilesPreviewRequest;
use crate::store::SessionStore;

/// Resolve the exact blob again on a worker. An unchanged path can only
/// open in a read-only preview and cannot replace the saved diff selection.
pub(super) struct PinnedDefinition {
    request: FilesPreviewRequest,
    head: GitObjectId,
    blob: BlobId,
}

impl PinnedDefinition {
    pub fn new(report: &FilesDefinitionsReport, hit: &DefinitionMatch) -> Self {
        let line = hit.declaration.line;
        Self {
            request: FilesPreviewRequest {
                side: DiffSide::Head,
                session_id: report.session_id.clone(),
                path: hit.path.clone(),
                lines: Some(LineRange {
                    start_line: line,
                    end_line: line,
                }),
                if_revision: Some(report.session_revision),
                context: None,
                link: None,
                repo: None,
                syntax: true,
            },
            head: report.comparison.head.clone(),
            blob: hit.blob_id.clone(),
        }
    }

    pub fn load(
        self,
        store: &SessionStore,
        revision: Revision,
        number: Option<usize>,
    ) -> eyre::Result<Screen> {
        let report = FilesPreviewOperation::execute(store, self.request)?;
        eyre::ensure!(
            report.commit == self.head && report.blob_id == self.blob,
            "The pinned declaration changed. Search again."
        );
        let mut viewer = ReferenceViewer::new(report);
        viewer.definition_number = number;
        Ok(Screen::Preview(Box::new(viewer), revision))
    }
}
