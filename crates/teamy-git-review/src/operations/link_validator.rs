use super::FilesPreviewOperation as Preview;
use super::LinkCheck;
use super::LinkStatus;
use super::LinkValidation;
use super::OperationError;
use super::PreviewTarget;
use crate::document::DocumentLink;
use crate::document::LinkTarget;
use crate::document::ReviewDocument;
use crate::domain::GitObjectId;
use crate::domain::LineRange;
use crate::domain::RepoRelativePath;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;
use crate::store::StoredSession;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::mem;
use std::path::Path;

type Occurrence<'a> = (usize, Option<&'a str>);
type ByPath<'a> = BTreeMap<&'a RepoRelativePath, Vec<Occurrence<'a>>>;

/// Group by commit and path so repeated citations share the same gix reader,
/// line count and heading index. Only one target's text is needed at a time.
#[derive(Debug)]
pub(super) struct LinkValidator {
    results: Vec<LinkCheck>,
    files_left: usize,
    bytes_left: u64,
}

impl LinkValidator {
    const MAX_COMMITS: usize = 32;
    const MAX_FILES: usize = 2048;
    const MAX_BYTES: u64 = 32 * 1024 * 1024;

    pub fn check(
        store: &SessionStore,
        session: &StoredSession,
        links: &[DocumentLink],
        repo: Option<&Path>,
    ) -> Result<LinkValidation, OperationError> {
        let mut local = ByPath::new();
        let mut code = BTreeMap::<&GitObjectId, ByPath>::new();
        let mut results = Vec::with_capacity(links.len());
        for (index, link) in links.iter().enumerate() {
            let status = match &link.target {
                LinkTarget::Local { path, fragment } => {
                    local
                        .entry(path)
                        .or_default()
                        .push((index, fragment.as_deref()));
                    LinkStatus::LimitReached
                }
                LinkTarget::Github {
                    commit,
                    path,
                    fragment,
                    ..
                } => {
                    if code.len() < Self::MAX_COMMITS || code.contains_key(commit) {
                        code.entry(commit)
                            .or_default()
                            .entry(path)
                            .or_default()
                            .push((index, fragment.as_deref()));
                    }
                    LinkStatus::LimitReached
                }
                LinkTarget::External => LinkStatus::External,
                LinkTarget::Unsupported => LinkStatus::Unsupported,
            };
            results.push(LinkCheck {
                number: link.number,
                status,
                blob_id: None,
                line_count: None,
                focus: None,
            });
        }
        let mut validator = Self {
            results,
            files_left: Self::MAX_FILES,
            bytes_left: Self::MAX_BYTES,
        };
        if !local.is_empty() {
            let reader = GitReviewReader::open(Path::new(&session.source.repo_path))?;
            validator.files(
                &reader,
                &session.comparison.head,
                local,
                session.source.folders.is_some(),
            );
        }
        validator.citations(store, session, code, repo)?;
        let verified = validator
            .results
            .iter()
            .filter(|r| r.status == LinkStatus::Verified)
            .count();
        let problems = validator
            .results
            .iter()
            .filter(|r| r.status.is_problem())
            .count();
        Ok(LinkValidation {
            verified,
            problems,
            unchecked: validator.results.len() - verified - problems,
            results: validator.results,
        })
    }

    fn citations(
        &mut self,
        store: &SessionStore,
        session: &StoredSession,
        mut code: BTreeMap<&GitObjectId, ByPath<'_>>,
        repo: Option<&Path>,
    ) -> Result<(), OperationError> {
        if code.is_empty() && repo.is_none() {
            return Ok(());
        }
        let mut visit = |reader: GitReviewReader| {
            code.retain(|commit, paths| {
                if self.files_left == 0 {
                    return false;
                }
                if reader.verify_commit(commit).is_err() {
                    return true;
                }
                self.files(&reader, commit, mem::take(paths), false);
                false
            });
            code.is_empty().then_some(())
        };
        if let Some(path) = repo {
            let _ = visit(GitReviewReader::open(path)?);
        } else {
            let _ = PreviewTarget::search(store, session, visit)?;
        }
        for paths in code.into_values() {
            for (index, _) in paths.into_values().flatten() {
                self.results[index].status = LinkStatus::MissingCommit;
            }
        }
        Ok(())
    }

    fn files(
        &mut self,
        reader: &GitReviewReader,
        commit: &GitObjectId,
        paths: ByPath<'_>,
        partial: bool,
    ) {
        for (path, occurrences) in paths.into_iter().take(self.files_left) {
            self.files_left -= 1;
            let (blob_id, size) = match reader.pinned_blob(commit, path) {
                Ok(Some(blob)) => blob,
                other => {
                    let status = match other {
                        Err(_) => LinkStatus::Unavailable,
                        _ if partial => LinkStatus::OutsideSnapshot,
                        _ => LinkStatus::MissingFile,
                    };
                    for (index, _) in occurrences {
                        self.results[index].status = status;
                    }
                    continue;
                }
            };
            for &(index, fragment) in &occurrences {
                let result = &mut self.results[index];
                result.blob_id = Some(blob_id.clone());
                if fragment.is_none() {
                    result.status = LinkStatus::Verified;
                }
            }
            if size > self.bytes_left.min(Preview::MAX_BYTES)
                || !occurrences.iter().any(|(_, f)| f.is_some())
            {
                continue;
            }
            self.bytes_left -= size;
            match reader.read_text(&blob_id) {
                Ok(text) => self.fragments(path, &text, &occurrences),
                Err(_) => {
                    for (index, fragment) in occurrences {
                        if fragment.is_some() {
                            self.results[index].status = LinkStatus::Unavailable;
                        }
                    }
                }
            }
        }
    }

    fn fragments(&mut self, path: &RepoRelativePath, text: &str, occurrences: &[Occurrence<'_>]) {
        let count = text.lines().count();
        if count > Preview::MAX_LINES {
            return;
        }
        let mut headings = None;
        for &(index, fragment) in occurrences {
            let Some(fragment) = fragment else { continue };
            let result = &mut self.results[index];
            result.line_count = Some(count);
            let lines = LinkTarget::line_range(fragment).or_else(|| {
                if !path.is_markdown() {
                    return None;
                }
                let headings = headings.get_or_insert_with(|| {
                    ReviewDocument::markdown_navigation(path, text)
                        .headings
                        .into_iter()
                        .map(|h| (h.fragment, h.line))
                        .collect::<HashMap<_, _>>()
                });
                let &line = headings.get(fragment)?;
                LineRange::new(line, line).ok()
            });
            match lines {
                Some(range) if range.end_line <= count => {
                    result.status = LinkStatus::Verified;
                    result.focus = Some(range);
                }
                Some(_) => result.status = LinkStatus::OutsideFile,
                None => result.status = LinkStatus::UnresolvedFragment,
            }
        }
    }
}
