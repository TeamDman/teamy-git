use super::FilesDefinitionsReport;
use super::FilesDefinitionsRequest;
use super::unchanged_definitions::SourceBlob;
use crate::domain::ComparisonIdentity;
use crate::domain::DiffSide;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::git_review::GitReviewReader;
use crate::store::StoredSession;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use tracing::Span;

#[derive(Debug, PartialEq, Eq)]
struct Pins {
    session: SessionId,
    revision: Revision,
    comparison: ComparisonIdentity,
    repository: PathBuf,
    changed_paths_only: bool,
}

/// Owned by one attached review. Stores a bounded list of paths and small,
/// unranked answers. No file bodies, syntax trees or model context survive.
#[derive(Debug, Default)]
pub struct DefinitionCache {
    pins: Option<Pins>,
    recent: VecDeque<FilesDefinitionsReport>,
    sources: Option<(DiffSide, Arc<[SourceBlob]>)>,
}

impl DefinitionCache {
    const MAX_REPORTS: usize = 16;
    const REPORT_BYTES: usize = 256 * 1024;
    const INVENTORY_BYTES: usize = 8 * 1024 * 1024;

    pub(super) fn lookup(
        &mut self,
        request: &FilesDefinitionsRequest,
        session: &StoredSession,
        reader: &GitReviewReader,
    ) -> Option<FilesDefinitionsReport> {
        let current = Pins {
            session: session.session_id.clone(),
            revision: session.revision,
            comparison: session.comparison.clone(),
            repository: reader.repo_path().to_owned(),
            changed_paths_only: session.source.changed_paths_only(),
        };
        if self.pins.as_ref() != Some(&current) {
            self.recent.clear();
            self.sources = None;
            self.pins = Some(current);
            return None;
        }
        let index = self.recent.iter().position(|r| {
            r.side == request.side
                && r.scope == request.scope
                && r.symbol == request.symbol
                && r.path == request.path
        })?;
        let hit = self.recent.remove(index)?;
        self.recent.push_front(hit.clone());
        Span::current().record("reused_result", true);
        Some(hit)
    }

    pub(super) fn remember(&mut self, report: &FilesDefinitionsReport) {
        // Estimate retained bytes of a clone, whose strings fit their contents.
        let mut size = size_of_val(report.definitions.as_slice())
            + report.symbol.as_deref().map_or(0, str::len)
            + report.path.as_ref().map_or(0, |p| p.as_str().len());
        for hit in &report.definitions {
            let decl = &hit.declaration;
            size += hit.path.as_str().len()
                + hit.blob_id.as_str().len()
                + decl.name.len()
                + decl.container.as_deref().map_or(0, str::len)
                + decl.parameters.as_deref().map_or(0, str::len)
                + decl.template_branch.as_deref().map_or(0, str::len);
            if size > Self::REPORT_BYTES {
                return;
            }
        }
        if size > Self::REPORT_BYTES
            || report.recommendation.is_some()
            || report.outline_query.is_some()
        {
            return;
        }
        if self.recent.len() == Self::MAX_REPORTS {
            self.recent.pop_back();
        }
        self.recent.push_front(report.clone());
    }

    pub(super) fn sources(&self, side: DiffSide) -> Option<Arc<[SourceBlob]>> {
        self.sources
            .as_ref()
            .filter(|(pin, _)| *pin == side)
            .map(|(_, sources)| Arc::clone(sources))
    }

    pub(super) fn remember_sources(&mut self, side: DiffSide, sources: &Arc<[SourceBlob]>) {
        let bytes = sources
            .iter()
            .map(SourceBlob::retained_bytes)
            .sum::<usize>();
        if bytes <= Self::INVENTORY_BYTES {
            self.sources = Some((side, Arc::clone(sources)));
        }
    }
}
