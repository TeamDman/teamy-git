use super::DefinitionMatch;
use super::DefinitionRecommendation;
use super::FilesDefinitionsOperation;
use super::FilesDefinitionsReport;
use super::OperationError;
use crate::domain::BlobId;
use crate::domain::RepoRelativePath;
use crate::git_review::GitReviewReader;
use crate::git_review::LoadedBlobContent;
use crate::store::SessionStore;
use teamy_git_decisions::Consensus;
use teamy_git_decisions::OPTIONS;
use teamy_git_symbols::has_name;
use tokio::task;

impl FilesDefinitionsOperation {
    /// Recommend a result without reordering any candidates or navigating.
    /// Only the pinned call site (up to seven lines) and declaration labels go to the local model.
    ///
    /// # Errors
    /// Rejects outlines, unsupported candidate counts, stale pins and a line
    /// without the queried name. A missing local model is never downloaded.
    pub async fn rank(
        store: SessionStore,
        report: FilesDefinitionsReport,
        from: RepoRelativePath,
        line: usize,
    ) -> eyre::Result<FilesDefinitionsReport> {
        Self::can_rank(&report)?;
        let (mut report, from, blob_id, excerpt, labels) = task::spawn_blocking(move || {
            let (blob_id, excerpt) = Self::caller(&store, &report, &from, line)?;
            let labels = report
                .definitions
                .iter()
                .map(Self::label)
                .collect::<Vec<_>>();
            Ok::<_, OperationError>((report, from, blob_id, excerpt, labels))
        })
        .await??;
        let decision = Consensus::compare(
            "Which declaration best matches this use of the name?",
            &excerpt,
            &labels,
        )
        .await?;
        report.recommendation = Some(DefinitionRecommendation {
            from,
            blob_id,
            line,
            decision,
        });
        Ok(report)
    }

    /// # Errors
    /// Rejects results that cannot be ranked by the local decision model.
    pub fn can_rank(report: &FilesDefinitionsReport) -> Result<(), OperationError> {
        if report.symbol.is_none() {
            return Err(OperationError::invalid(
                "Look up an exact name to rank its declarations.",
            ));
        }
        if !OPTIONS.contains(&report.definitions.len()) {
            return Err(OperationError::invalid(
                "Local ranking needs 2 to 20 matching declarations.",
            ));
        }
        Ok(())
    }

    fn caller(
        store: &SessionStore,
        report: &FilesDefinitionsReport,
        from: &RepoRelativePath,
        line: usize,
    ) -> Result<(BlobId, String), OperationError> {
        let session = store.load_session(&report.session_id)?;
        if report.session_revision != session.revision || report.comparison != session.comparison {
            return Err(OperationError::invalid(
                "The comparison changed. Search again.",
            ));
        }
        let reader = GitReviewReader::open_source(&session.source)?;
        let file = reader
            .changed_entry_on(&session.comparison, from, report.side)?
            .filter(|f| f.path_on(report.side) == Some(from))
            .ok_or_else(|| OperationError::missing("changed file on the selected side", from))?;
        let LoadedBlobContent::Utf8Text { blob_id, text } =
            reader.load_content(&file, report.side)?
        else {
            return Err(OperationError::invalid(
                "Choose a readable source line for local ranking.",
            ));
        };
        let excerpt = call_excerpt(&text, line, report.symbol.as_deref().unwrap_or_default())?;
        Ok((
            blob_id,
            format!("{} at line {line}\n{excerpt}", from.file_name()),
        ))
    }

    fn label(hit: &DefinitionMatch) -> String {
        let decl = &hit.declaration;
        let kind = decl.kind.label();
        let test = hit
            .path
            .as_str()
            .split('/')
            .any(|part| matches!(part, "test" | "tests" | "__tests__"));
        let origin = if test { "test" } else { "source" };
        let label = decl.signature();
        // Keep the file and line distinct even with long generic signatures.
        let name = clip(&label, 275);
        let file = clip(hit.path.file_name(), 145);
        format!("{name} ({kind}, {origin}, {} line {})", file, decl.line)
    }
}

fn clip(label: &str, limit: usize) -> &str {
    &label[..label.floor_char_boundary(limit)]
}

/// Keep at most six preceding lines. Drop earlier context before truncating
/// the indicated line or splitting a Unicode character.
fn call_excerpt(text: &str, line: usize, name: &str) -> Result<String, OperationError> {
    let size = line.min(7);
    let lines = text
        .lines()
        .skip(line.saturating_sub(7))
        .take(size)
        .map(str::trim)
        .collect::<Vec<_>>();
    let Some(source) = lines.last().filter(|_| lines.len() == size) else {
        return Err(OperationError::invalid(
            "Select an existing source line for local ranking.",
        ));
    };
    if !has_name(source, name) {
        return Err(OperationError::invalid(
            "The selected source line does not contain that name.",
        ));
    }
    if source.len() > 2048 {
        return Err(OperationError::invalid(
            "The selected line exceeds 2048 bytes. Choose a shorter use of this name.",
        ));
    }
    let mut start = size - 1;
    let mut remaining = 2048 - source.len();
    while start > 0 && remaining > lines[start - 1].len() {
        start -= 1;
        remaining -= lines[start].len() + 1;
    }
    Ok(lines[start..].join("\n"))
}

#[test]
fn call_site_is_bounded_and_never_includes_following_text() {
    let input = "earlier\n1\n2\n3\n4\n5\n6\n   parser.load();\r\nprivate";
    assert_eq!(
        call_excerpt(input, 8, "load").unwrap(),
        "1\n2\n3\n4\n5\n6\nparser.load();"
    );
    let long = format!("{}\nδ.load();\nlater", "π".repeat(2000));
    assert_eq!(call_excerpt(&long, 2, "load").unwrap(), "δ.load();");
    call_excerpt(input, 0, "load").unwrap_err();
    call_excerpt(input, 10, "load").unwrap_err();
    call_excerpt(input, 9, "load").unwrap_err();
    call_excerpt(&long, 1, "π").unwrap_err();
}
