use super::FilesDiffOperation;
use super::FilesListOperation;
use super::FilesSearchReport;
use super::FilesSearchRequest;
use super::OperationError;
use super::SearchMatch;
use crate::document::FindHit;
use crate::document::FindPattern;
use crate::document::SourceDiff;
use crate::domain::ChangedFile;
use crate::domain::EolMode;
use crate::domain::RenderMode;
use crate::domain::SearchOptions;
use crate::domain::StateProvenance;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct FilesSearchOperation;

impl FilesSearchOperation {
    pub const PAGE_SIZE: usize = 100;

    /// Search the pinned source text. Count in parallel first, then materialize
    /// excerpts only in files that intersect the requested page. A one-letter
    /// query should never keep one result object per occurrence in memory.
    ///
    /// # Errors
    /// Rejects invalid input, missing paths and errors reading the comparison.
    pub fn execute(
        store: &SessionStore,
        request: FilesSearchRequest,
    ) -> Result<FilesSearchReport, OperationError> {
        let FilesSearchRequest {
            session_id,
            filter,
            eol,
            path,
            options,
            offset,
            limit,
        } = request;
        if !(1..=1000).contains(&limit) {
            return Err(OperationError::invalid(
                "Search limit must be between 1 and 1000.",
            ));
        }
        let pattern = FindPattern::new(&options.find).map_err(OperationError::invalid)?;
        let session = store.load_session(&session_id)?;
        let (reader, files) =
            FilesListOperation::matching_changes(&session, &filter, path.as_ref())?;
        let counts = FilesListOperation::map_contents(
            &reader,
            files,
            filter.content,
            eol,
            |mut file, content| {
                let diff = FilesDiffOperation::source_diff(
                    &file,
                    &content,
                    RenderMode::PlainSource,
                    false,
                );
                let count = diff.map(|diff| Self::hits(&diff, &pattern, &options).count());
                // The page pass reads only files with visible matches.
                file.added_lines = Vec::new();
                file.deletions = Vec::new();
                (file, count)
            },
        )?;
        let mut report = FilesSearchReport {
            session_id,
            session_revision: session.revision,
            comparison: session.comparison,
            filter,
            eol,
            path,
            matching_files: counts.len(),
            files_searched: 0,
            files_with_matches: 0,
            match_count: 0,
            offset,
            limit,
            matches: Vec::with_capacity(limit),
            provenance: StateProvenance::Saved,
        };
        for (mut file, count) in counts {
            let Some(count) = count else {
                continue;
            };
            report.files_searched += 1;
            if count == 0 {
                continue;
            }
            report.files_with_matches += 1;
            let before = report.match_count;
            report.match_count += count;
            if report.match_count <= offset || report.matches.len() == limit {
                continue;
            }
            let diff = Self::load(&reader, &mut file, eol)?
                .ok_or_else(|| OperationError::invalid("Search result is no longer readable."))?;
            let skip = offset.saturating_sub(before);
            let remaining = limit - report.matches.len();
            for hit in Self::hits(&diff, &pattern, &options)
                .skip(skip)
                .take(remaining)
            {
                report.matches.push(SearchMatch::new(
                    offset + report.matches.len() + 1,
                    &file.path,
                    &diff.lines[hit.row],
                    hit,
                ));
            }
        }
        Ok(report)
    }

    fn load(
        reader: &GitReviewReader,
        file: &mut ChangedFile,
        eol: EolMode,
    ) -> Result<Option<SourceDiff>, OperationError> {
        let content = reader.read_aligned(file, eol)?;
        Ok(FilesDiffOperation::source_diff(
            file,
            &content,
            RenderMode::PlainSource,
            false,
        ))
    }

    fn hits<'a>(
        diff: &'a SourceDiff,
        pattern: &'a FindPattern,
        options: &'a SearchOptions,
    ) -> impl Iterator<Item = FindHit> + 'a {
        diff.lines
            .iter()
            .enumerate()
            .filter(|(_, line)| options.includes(line))
            .flat_map(|(i, line)| pattern.hits(i, &line.text))
    }
}
