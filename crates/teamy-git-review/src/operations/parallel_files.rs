use super::FilesListOperation;
use super::OperationError;
use crate::domain::ChangedFile;
use crate::domain::EolMode;
use crate::domain::FileFilter;
use crate::git_review::ChangeContent;
use crate::git_review::GitReviewError;
use crate::git_review::GitReviewReader;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::thread;

impl FilesListOperation {
    /// Apply the content filter after reading each pair once. Checks and
    /// search can consume the same decoded blobs without an extra Git walk.
    pub(super) fn map_contents<T: Send>(
        reader: &GitReviewReader,
        files: Vec<ChangedFile>,
        filter: &FileFilter,
        eol: EolMode,
        process: impl Fn(ChangedFile, ChangeContent) -> T + Sync,
    ) -> Result<Vec<T>, OperationError> {
        let results = Self::map_files(reader, files, |reader, mut file| {
            Ok(Self::matching_content(reader, &mut file, filter, eol)?
                .map(|content| process(file, content)))
        })?;
        Ok(results.into_iter().flatten().collect())
    }

    pub(super) fn matching_content(
        reader: &GitReviewReader,
        file: &mut ChangedFile,
        filter: &FileFilter,
        eol: EolMode,
    ) -> Result<Option<ChangeContent>, OperationError> {
        let content = reader.read_aligned(file, eol)?;
        let matches = filter.matches_jar(content.jar.as_ref())
            && filter
                .content
                .is_none_or(|want| content.matches(file, want));
        Ok(matches.then_some(content))
    }

    /// Distribute blob reads across a bounded number of thread-local gix
    /// handles. Keep both output order and the first error in Git path order.
    pub(super) fn map_files<T: Send>(
        reader: &GitReviewReader,
        files: Vec<ChangedFile>,
        process: impl Fn(&GitReviewReader, ChangedFile) -> Result<T, OperationError> + Sync,
    ) -> Result<Vec<T>, OperationError> {
        read_in_order(reader, files, 64, process)
    }
}

pub(super) const MAX_WORKERS: usize = 8;

/// Clone one handle per worker, then restore input order before reporting
/// results or the first failure. A job may read a file or a complete tree diff.
pub(super) fn read_in_order<S: Clone + Send, I: Send, T: Send>(
    source: &S,
    inputs: Vec<I>,
    minimum: usize,
    process: impl Fn(&S, I) -> Result<T, OperationError> + Sync,
) -> Result<Vec<T>, OperationError> {
    let workers = (inputs.len() / minimum)
        .min(MAX_WORKERS)
        .min(thread::available_parallelism().map_or(1, usize::from));
    if workers < 2 {
        return inputs
            .into_iter()
            .map(|input| process(source, input))
            .collect();
    }

    let count = inputs.len();
    let queue = Mutex::new(inputs.into_iter().enumerate());
    let error = |detail| {
        OperationError::Git(GitReviewError::ReadFailed {
            operation: "read changed files",
            detail,
        })
    };
    let mut output = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let (reader, queue, process) = (source.clone(), &queue, &process);
            let handle = thread::Builder::new()
                .name("review-files".into())
                .spawn_scoped(scope, move || {
                    let mut results = Vec::new();
                    loop {
                        let next = queue.lock().unwrap_or_else(PoisonError::into_inner).next();
                        let Some((i, input)) = next else {
                            break;
                        };
                        results.push((i, process(&reader, input)));
                    }
                    results
                })
                .map_err(|e| error(e.to_string()))?;
            handles.push(handle);
        }
        let mut results = Vec::with_capacity(count);
        for handle in handles {
            results.extend(
                handle
                    .join()
                    .map_err(|_panic| error("a review worker panicked".into()))?,
            );
        }
        Ok::<_, OperationError>(results)
    })?;
    output.sort_unstable_by_key(|(i, _)| *i);
    output.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::FileChangeKind;
    use crate::domain::RepoRelativePath;
    use gix::ThreadSafeRepository;
    use gix::create;
    use gix::open;
    use tempfile::TempDir;

    #[test]
    fn result_order_and_first_error_follow_the_input_paths() -> eyre::Result<()> {
        let root = TempDir::new()?;
        let _repository = ThreadSafeRepository::init_opts(
            root.path(),
            create::Kind::Bare,
            create::Options::default(),
            open::Options::isolated(),
        )?;
        let reader = GitReviewReader::open(root.path())?;
        let files = (0..320)
            .map(|i| ChangedFile {
                path: RepoRelativePath::parse(format!("File{i:03}.java")).unwrap(),
                old_path: None,
                change_kind: FileChangeKind::Added,
                base_mode: None,
                head_mode: None,
                base_blob_id: None,
                head_blob_id: None,
                added_lines: Vec::new(),
                deletions: Vec::new(),
            })
            .collect::<Vec<_>>();
        let paths = FilesListOperation::map_files(&reader, files.clone(), |_, file| {
            thread::yield_now();
            Ok(file.path)
        })?;
        assert_eq!(paths.len(), files.len());
        assert!(paths.is_sorted());
        let err = FilesListOperation::map_files(&reader, files, |_, file| {
            if matches!(file.path.as_str(), "File001.java" | "File002.java") {
                return Err(OperationError::invalid(file.path));
            }
            Ok(file.path)
        })
        .unwrap_err();
        assert_eq!(err, OperationError::invalid("File001.java"));
        Ok(())
    }
}
