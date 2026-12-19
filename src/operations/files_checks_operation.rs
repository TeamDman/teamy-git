use super::CheckSummary;
use super::FilesChecksReport;
use super::FilesDiffOperation;
use super::FilesListOperation;
use super::OperationError;
use super::ReviewCheck;
use crate::document::SourceDiff;
use crate::domain::DiffSide;
use crate::domain::FileChangeKind;
use crate::domain::FileFilter;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use crate::store::SessionStore;
use std::collections::BTreeMap;
use teamy_git_checks::ReviewTopic;
use teamy_git_checks::inspect_change;
use teamy_git_checks::supports_code_checks;

#[derive(Debug)]
pub struct FilesChecksOperation;

impl FilesChecksOperation {
    /// Return review questions in pinned path, change and line order. A
    /// question does not create a draft, mark a file, or modify the session.
    ///
    /// # Errors
    /// Returns validation, store, or committed object read errors.
    pub fn execute(
        store: &SessionStore,
        session_id: SessionId,
        filter: FileFilter,
        path: Option<RepoRelativePath>,
        include_new_throws: bool,
    ) -> Result<FilesChecksReport, OperationError> {
        let session = store.load_session(&session_id)?;
        let (reader, mut files) = FilesListOperation::changes(&session)?;
        if let Some(name) = &path {
            files.retain(|f| &f.path == name);
            if files.is_empty() {
                return Err(OperationError::missing("changed file", name));
            }
        }
        let matching_files = {
            let matches = filter.predicate();
            files.retain(|file| {
                matches(
                    &file.path,
                    file.old_path.as_ref(),
                    file.change_kind,
                    ReviewStatus::for_path(&file.path, &session.reviewed_files),
                )
            });
            files.len()
        };
        let results = FilesListOperation::map_files(&reader, files, |reader, mut file| {
            let content = reader.read_change(&mut file)?;
            let Some(diff) =
                FilesDiffOperation::source_diff(&file, &content, RenderMode::PlainSource, false)
            else {
                return Ok(None);
            };
            let skip_new_throws = !include_new_throws && file.change_kind == FileChangeKind::Added;
            Ok(Some(Self::inspect(&file.path, &diff, skip_new_throws)))
        })?;
        let mut checks = Vec::new();
        let mut counts = BTreeMap::new();
        let mut files_checked = 0;
        let mut files_with_checks = 0;
        let mut skipped_throws = 0;
        for (items, skipped) in results.into_iter().flatten() {
            skipped_throws += skipped;
            files_checked += 1;
            files_with_checks += usize::from(!items.is_empty());
            for mut check in items {
                check.number = checks.len() + 1;
                *counts.entry(check.topic).or_default() += 1;
                checks.push(check);
            }
        }
        let topics = counts
            .into_iter()
            .map(|(topic, count)| CheckSummary {
                topic,
                count,
                question: topic.question().into(),
            })
            .collect();
        Ok(FilesChecksReport {
            session_id,
            session_revision: session.revision,
            comparison: session.comparison,
            filter,
            path,
            matching_files,
            include_new_throws,
            skipped_throws,
            files_checked,
            files_with_checks,
            topics,
            checks,
            focus: None,
            provenance: StateProvenance::Saved,
        })
    }

    fn inspect(
        path: &RepoRelativePath,
        diff: &SourceDiff,
        skip_new_throws: bool,
    ) -> (Vec<ReviewCheck>, usize) {
        let mut skipped = 0;
        let code = path.extension().is_some_and(supports_code_checks);
        let mut checks = Vec::new();
        for (i, &start) in diff.changes.iter().enumerate() {
            let mut before = Vec::new();
            let mut after = Vec::new();
            for line in diff.lines[start..].iter().take_while(|l| l.is_change()) {
                if line.head_line.is_some() {
                    after.push(line);
                } else {
                    before.push(line);
                }
            }
            let context = diff.lines[..start]
                .iter()
                .rev()
                .filter(|l| l.head_line.is_some())
                .take(4)
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>();
            let removed = before.iter().map(|l| l.text.as_str()).collect::<Vec<_>>();
            let added = after.iter().map(|l| l.text.as_str()).collect::<Vec<_>>();
            let preceding = context.into_iter().rev().collect::<Vec<_>>();
            for check in inspect_change(&removed, &added, &preceding, code) {
                if skip_new_throws
                    && check.on_head
                    && check.topic == ReviewTopic::Failure
                    && added[check.offset].trim_start().starts_with("throw")
                {
                    skipped += 1;
                    continue;
                }
                let (side, line) = if check.on_head {
                    (DiffSide::Head, after[check.offset].head_line)
                } else {
                    (DiffSide::Base, before[check.offset].base_line)
                };
                if let Some(line) = line {
                    checks.push(ReviewCheck {
                        number: 0,
                        path: path.clone(),
                        change: i + 1,
                        side,
                        line,
                        topic: check.topic,
                    });
                }
            }
        }
        (checks, skipped)
    }
}
