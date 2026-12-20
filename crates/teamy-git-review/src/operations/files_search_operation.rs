use super::FilesListOperation;
use super::FilesSearchReport;
use super::FilesSearchRequest;
use super::OperationError;
use super::SearchMatch;
use super::search_document::SearchDocument;
use crate::document::FindHit;
use crate::document::FindPattern;
use crate::document::SourceDiff;
use crate::domain::SearchOptions;
use crate::domain::StateProvenance;
use crate::store::SessionStore;

#[derive(Debug)]
pub struct FilesSearchOperation;

impl FilesSearchOperation {
    pub const PAGE_SIZE: usize = 100;

    /// Search pinned source text and default JAR listings. Count in parallel first, then materialize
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
        let counts = FilesListOperation::map_files(&reader, files, |reader, mut file| {
            let Some(doc) = SearchDocument::load(reader, &mut file, &filter, eol)? else {
                return Ok(None);
            };
            let count = doc
                .diff
                .map(|diff| Self::hits(&diff, &pattern, &options).count());
            // The page pass reads only files with visible matches.
            file.added_lines = Vec::new();
            file.deletions = Vec::new();
            Ok(Some((file, count, doc.truncated)))
        })?;
        let mut report = FilesSearchReport {
            session_id,
            session_revision: session.revision,
            comparison: session.comparison,
            filter,
            eol,
            path,
            matching_files: 0,
            truncated_listings: 0,
            files_searched: 0,
            files_with_matches: 0,
            match_count: 0,
            offset,
            limit,
            matches: Vec::with_capacity(limit),
            provenance: StateProvenance::Saved,
        };
        for (mut file, count, truncated) in counts.into_iter().flatten() {
            report.matching_files += 1;
            report.truncated_listings += usize::from(truncated);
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
            let (diff, listing) = SearchDocument::load(&reader, &mut file, &report.filter, eol)?
                .and_then(|doc| Some((doc.diff?, doc.listing)))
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
                    listing,
                    &diff.lines[hit.row],
                    hit,
                ));
            }
        }
        Ok(report)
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
