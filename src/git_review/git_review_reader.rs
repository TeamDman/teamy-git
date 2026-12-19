use super::GitReviewError as Error;
use super::LoadedBlobContent;
use super::UnifiedDiffParser;
use crate::domain::BlobId;
use crate::domain::ChangedFile;
use crate::domain::ComparisonIdentity;
use crate::domain::GitObjectId;
use crate::domain::NonAnchorableReason;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
#[cfg(windows)]
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Clone, Debug)]
pub struct GitReviewReader {
    repo_path: PathBuf,
    git_dir: PathBuf,
}

impl GitReviewReader {
    // Git for Windows rejects the verbatim prefix returned by canonicalize.
    // Keep canonical paths in the API and translate only at the Git boundary.
    fn git_path(path: &Path) -> PathBuf {
        if cfg!(windows)
            && let Some(verbatim) = path.to_str().and_then(|s| s.strip_prefix(r"\\?\"))
        {
            if let Some(unc) = verbatim.strip_prefix(r"UNC\") {
                return PathBuf::from(format!(r"\\{unc}"));
            }
            return PathBuf::from(verbatim);
        }
        path.to_owned()
    }

    fn git() -> Command {
        let mut cmd = Command::new("git");
        // These noninteractive reads use pipes. After Explorer launch, Windows
        // would otherwise allocate a fresh console for each Git subprocess.
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW.0);
        cmd.env("LC_ALL", "C")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .args([
                "-c",
                "core.fsmonitor=false",
                "-c",
                "gc.auto=0",
                "-c",
                "core.quotepath=false",
            ]);
        cmd
    }

    fn run(cmd: &mut Command, args: &[&str]) -> Result<Vec<u8>, Error> {
        let failed = |detail| Error::GitCommandFailed {
            command: args.join(" "),
            detail,
        };
        let output = cmd.args(args).output().map_err(|e| failed(e.to_string()))?;
        if !output.status.success() {
            return Err(failed(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ));
        }
        Ok(output.stdout)
    }

    fn read(&self, args: &[&str]) -> Result<Vec<u8>, Error> {
        Self::run(
            Self::git()
                .arg("--git-dir")
                .arg(Self::git_path(&self.git_dir)),
            args,
        )
    }

    /// # Errors
    /// Fails if Git cannot locate the repository or its metadata directory.
    pub fn open(repo_path: &Path) -> Result<Self, Error> {
        let missing = |detail| Error::RepositoryNotFound {
            path: repo_path.display().to_string(),
            detail,
        };
        let bytes = Self::run(
            Self::git().arg("-C").arg(Self::git_path(repo_path)),
            &["rev-parse", "--git-dir"],
        )
        .map_err(|e| missing(e.to_string()))?;
        let dir = str::from_utf8(&bytes)
            .map_err(|e| missing(e.to_string()))?
            .trim_end_matches(['\r', '\n']);
        let git_dir = repo_path
            .join(dir)
            .canonicalize()
            .map_err(|e| missing(e.to_string()))?;
        let repo_path = repo_path
            .canonicalize()
            .map_err(|e| missing(e.to_string()))?;
        Ok(Self { repo_path, git_dir })
    }

    #[must_use]
    pub fn repo_path(&self) -> &Path {
        &self.repo_path
    }

    #[must_use]
    pub fn git_dir(&self) -> &Path {
        &self.git_dir
    }

    fn verify(&self, oid: &str, kind: &str) -> Result<(), Error> {
        GitObjectId::parse(oid).map_err(|e| Error::invalid(e.to_string()))?;
        match self.read(&["cat-file", "-t", oid]) {
            Ok(bytes) if bytes.trim_ascii() == kind.as_bytes() => Ok(()),
            Err(Error::GitCommandFailed { command, detail })
                if !detail.contains("could not get object info")
                    && !detail.contains("Not a valid object name") =>
            {
                Err(Error::GitCommandFailed { command, detail })
            }
            _ => Err(Error::MissingGitObject {
                oid: oid.to_owned(),
                repo_path: self.repo_path.display().to_string(),
            }),
        }
    }

    /// # Errors
    /// Reports a missing object if the ID does not identify a local commit.
    pub fn verify_commit(&self, oid: &GitObjectId) -> Result<(), Error> {
        self.verify(oid.as_str(), "commit")
    }

    /// # Errors
    /// Fails for unavailable commits or a missing common ancestor.
    pub fn resolve_comparison(
        &self,
        base: GitObjectId,
        merge_base: Option<GitObjectId>,
        head: GitObjectId,
    ) -> Result<ComparisonIdentity, Error> {
        self.verify_commit(&base)?;
        self.verify_commit(&head)?;
        let merge_base = if let Some(id) = merge_base {
            self.verify_commit(&id)?;
            id
        } else {
            let output = self
                .read(&["merge-base", base.as_str(), head.as_str()])
                .map_err(|e| Error::invalid(e.to_string()))?;
            GitObjectId::parse(
                str::from_utf8(&output)
                    .map_err(|e| Error::invalid(e.to_string()))?
                    .trim(),
            )
            .map_err(|e| Error::invalid(e.to_string()))?
        };
        Ok(ComparisonIdentity {
            base,
            merge_base,
            head,
        })
    }

    /// # Errors
    /// Fails if the committed trees cannot be compared or decoded.
    pub fn list_changed_files(
        &self,
        comparison: &ComparisonIdentity,
    ) -> Result<Vec<ChangedFile>, Error> {
        let diff = |options: &[&str]| {
            let mut args = vec![
                "diff-tree",
                "-r",
                "-M",
                "--no-commit-id",
                "--no-abbrev",
                "--no-ext-diff",
                "--no-textconv",
            ];
            args.extend_from_slice(options);
            args.extend([
                comparison.merge_base.as_str(),
                comparison.head.as_str(),
                "--",
            ]);
            self.read(&args)
        };
        self.verify_commit(&comparison.merge_base)?;
        self.verify_commit(&comparison.head)?;
        let mut files = UnifiedDiffParser::parse_diff_tree_raw(&diff(&["-z"])?)?;
        let mut summaries = UnifiedDiffParser::parse_unified_zero_patch(&diff(&[
            "-p",
            "--unified=0",
            "--inter-hunk-context=0",
            "--no-color",
            "--src-prefix=a/",
            "--dst-prefix=b/",
        ])?)?;
        for file in &mut files {
            if let Some(summary) = summaries.remove(&file.path) {
                file.added_lines = summary.added_lines;
                file.deletions = summary.deletions;
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    /// # Errors
    /// Fails if the object is unavailable or is not a blob.
    pub fn read_blob_bytes(&self, blob_id: &BlobId) -> Result<Vec<u8>, Error> {
        self.verify(blob_id.as_str(), "blob")?;
        self.read(&["cat-file", "blob", blob_id.as_str()])
    }

    /// # Errors
    /// Fails if a recorded head blob cannot be read.
    pub fn load_head_content(&self, file: &ChangedFile) -> Result<LoadedBlobContent, Error> {
        let Some(blob_id) = file.head_blob_id.clone() else {
            return Ok(LoadedBlobContent::NonAnchorable {
                blob_id: None,
                reason: NonAnchorableReason::DeletedOnHead,
                byte_len: 0,
            });
        };
        if let Some(mode) = file.head_mode
            && !mode.is_regular_file()
        {
            return Ok(LoadedBlobContent::NonAnchorable {
                blob_id: Some(blob_id),
                reason: NonAnchorableReason::UnsupportedFileType,
                byte_len: 0,
            });
        }
        let bytes = self.read_blob_bytes(&blob_id)?;
        let byte_len = bytes.len();
        let reason = if bytes.contains(&0) {
            NonAnchorableReason::BinaryContent
        } else if let Ok(text) = String::from_utf8(bytes) {
            return Ok(LoadedBlobContent::Utf8Text { blob_id, text });
        } else {
            NonAnchorableReason::InvalidUtf8
        };
        Ok(LoadedBlobContent::NonAnchorable {
            blob_id: Some(blob_id),
            reason,
            byte_len,
        })
    }
}
