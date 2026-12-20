use super::FilesLinksOperation;
use super::FilesPreviewRequest;
use super::OperationError as Error;
use crate::document::LinkTarget;
use crate::domain::DiffSide;
use crate::domain::GitObjectId;
use crate::domain::RepoRelativePath;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;
use crate::store::StoredSession;
use std::path::Path;

#[derive(Debug)]
pub(super) struct PreviewTarget {
    pub reader: GitReviewReader,
    pub repository: String,
    pub commit: GitObjectId,
    pub path: RepoRelativePath,
    pub fragment: Option<String>,
}

impl PreviewTarget {
    pub fn resolve(
        store: &SessionStore,
        session: &StoredSession,
        request: &FilesPreviewRequest,
    ) -> Result<Self, Error> {
        let target = if let Some(number) = request.link {
            if request.side != DiffSide::Head {
                return Err(Error::invalid(
                    "Numbered links are from head Markdown. Use --side base with a direct file path.",
                ));
            }
            if request.lines.is_some() {
                return Err(Error::invalid("choose a link or a line range"));
            }
            FilesLinksOperation::in_session(session, &request.path)?
                .links
                .into_iter()
                .find(|item| item.number == number)
                .ok_or_else(|| Error::missing("Markdown link", number))?
                .target
        } else {
            LinkTarget::Local {
                path: request.path.clone(),
                fragment: None,
            }
        };
        match target {
            LinkTarget::Local { path, fragment } => {
                if request.repo.is_some() {
                    return Err(Error::invalid(
                        "--repo applies only to a pinned GitHub link",
                    ));
                }
                Ok(Self {
                    reader: GitReviewReader::open_source(&session.source)?,
                    repository: session.source.repository_name(),
                    commit: session.comparison.commit(request.side).clone(),
                    path,
                    fragment,
                })
            }
            LinkTarget::Github {
                repository,
                commit,
                path,
                fragment,
            } => {
                let reader = Self::locate(
                    store,
                    session,
                    &repository,
                    &commit,
                    request.repo.as_deref(),
                )?;
                Ok(Self {
                    reader,
                    repository,
                    commit,
                    path,
                    fragment,
                })
            }
            LinkTarget::External => Err(Error::invalid(
                "external web link has no pinned file to preview",
            )),
            LinkTarget::Unsupported => Err(Error::invalid("unsupported link destination")),
        }
    }

    fn locate(
        store: &SessionStore,
        session: &StoredSession,
        repository: &str,
        commit: &GitObjectId,
        explicit: Option<&Path>,
    ) -> Result<GitReviewReader, Error> {
        if let Some(repo) = explicit {
            let reader = GitReviewReader::open(repo)?;
            reader.verify_commit(commit)?;
            return Ok(reader);
        }
        let found = Self::search(store, session, |reader| {
            reader.verify_commit(commit).ok().map(|()| reader)
        })?;
        found.ok_or_else(|| {
            Error::invalid(format!(
                "Add the local {repository} repository containing commit {} to the workspace, or supply --repo. No remote was contacted.",
                commit.short()
            ))
        })
    }

    /// Visit the current review first and each explicit workspace root
    /// at most once, stopping as soon as the requested commits are located.
    pub(super) fn search<T>(
        store: &SessionStore,
        session: &StoredSession,
        mut visit: impl FnMut(GitReviewReader) -> Option<T>,
    ) -> Result<Option<T>, Error> {
        // The repository name in a document is never a filesystem argument.
        // Only try the current review and explicit repository roots. Do not
        // crawl parents, sibling directories or the rest of the machine.
        let local = Path::new(&session.source.repo_path);
        if let Ok(reader) = GitReviewReader::open(local)
            && let Some(result) = visit(reader)
        {
            return Ok(Some(result));
        }
        for root in store.workspace()?.roots {
            let root = Path::new(&root);
            if let Ok(reader) = GitReviewReader::open_root(root)
                && let Some(result) = visit(reader)
            {
                return Ok(Some(result));
            }
        }
        Ok(None)
    }
}
