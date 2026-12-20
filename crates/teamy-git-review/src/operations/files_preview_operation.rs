use super::FilesPreviewReport;
use super::FilesPreviewRequest;
use super::OperationError as Error;
use super::PreviewTarget;
use crate::document::LinkTarget;
use crate::document::ReviewDocument;
use crate::document::SourceDiff;
use crate::domain::DiffSide;
use crate::domain::LineRange;
use crate::domain::RepoRelativePath;
use crate::domain::StateProvenance;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct FilesPreviewOperation;

impl FilesPreviewOperation {
    pub(super) const MAX_BYTES: u64 = 2 * 1024 * 1024;
    pub(super) const MAX_LINES: usize = 100_000;

    /// Read a file from either side of the comparison or the exact commit named in a Markdown link.
    /// No working tree, mutable reference or network fallback is allowed.
    ///
    /// # Errors
    /// Rejects missing, unsupported, oversized or non-text files and unresolved fragments.
    pub fn execute(
        store: &SessionStore,
        request: FilesPreviewRequest,
    ) -> Result<FilesPreviewReport, Error> {
        let session = store.load_session(&request.session_id)?;
        if let Some(revision) = request.if_revision {
            Error::check_revision(&session, revision)?;
        }
        let target = PreviewTarget::resolve(store, &session, &request)?;
        let Some((blob_id, text)) =
            target
                .reader
                .pinned_text(&target.commit, &target.path, Self::MAX_BYTES)?
        else {
            let message = if session.source.changed_paths_only()
                && target.commit == *session.comparison.commit(request.side)
            {
                "file in folder snapshot (only changed paths were saved)"
            } else {
                "file at the pinned commit"
            };
            return Err(Error::missing(message, &target.path));
        };
        if text.lines().count() > Self::MAX_LINES {
            return Err(Error::invalid(
                "file exceeds the 100,000 line preview limit",
            ));
        }
        let (focus, heading) = if let Some(fragment) = target.fragment {
            let (range, heading) = Self::focus(&target.path, &text, &fragment)?;
            (Some(range), heading)
        } else {
            (request.lines, None)
        };
        let mut source = SourceDiff::one_side(&text, request.side);
        let line_count = source.lines.len();
        if let Some(range) = focus
            && (range.start_line == 0
                || range.end_line < range.start_line
                || range.end_line > line_count)
        {
            return Err(Error::invalid(format!(
                "requested lines are outside this file ({line_count} lines)"
            )));
        }
        if request.syntax {
            match request.side {
                DiffSide::Base => source.highlight(&target.path, Some(&text), None),
                DiffSide::Head => source.highlight(&target.path, None, Some(&text)),
            }
        }
        let mut lines = source.lines;
        if let Some(n) = request.context {
            let start = focus
                .map_or(1, |r| r.start_line)
                .saturating_sub(1)
                .saturating_sub(n);
            let end = focus.map_or(1, |r| r.end_line).saturating_add(n);
            lines.truncate(end);
            lines.drain(..start);
        }
        Ok(FilesPreviewReport {
            session_id: request.session_id,
            session_revision: session.revision,
            origin: request.path,
            link: request.link,
            repository: target.repository,
            commit: target.commit,
            side: request.side,
            path: target.path,
            blob_id,
            focus,
            heading,
            line_count,
            lines,
            provenance: StateProvenance::Saved,
        })
    }

    fn focus(
        path: &RepoRelativePath,
        text: &str,
        fragment: &str,
    ) -> Result<(LineRange, Option<usize>), Error> {
        if let Some(lines) = LinkTarget::line_range(fragment) {
            return Ok((lines, None));
        }
        if path.is_markdown()
            && let Some(heading) = ReviewDocument::markdown_navigation(path, text)
                .headings
                .into_iter()
                .find(|h| h.fragment == fragment)
        {
            let range = LineRange::new(heading.line, heading.line).map_err(Error::invalid)?;
            return Ok((range, Some(heading.number)));
        }
        Err(Error::invalid(
            "the link fragment does not match a heading or a line range",
        ))
    }
}
