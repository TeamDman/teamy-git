use crate::cli::draft_body_input::DraftBodyInput;
use crate::cli::output::CliOutput;
use crate::domain::BlobId;
use crate::domain::ByteRange;
use crate::domain::DiffSide;
use crate::domain::DraftId;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::EditorAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Open a draft on the selected source bytes or an existing local comment.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowCommentArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Existing draft to open. Leave the side and byte arguments out for this.
    #[facet(args::named)]
    pub draft: Option<String>,
    /// Path of the selected file.
    #[facet(args::named)]
    pub path: Option<String>,
    /// Side of the comparison (head by default, base for removed text).
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// Pinned blob ID on the selected side.
    #[facet(args::named)]
    pub blob_id: Option<String>,
    /// Inclusive UTF-8 byte offset in the pinned blob.
    #[facet(args::named)]
    pub byte_start: Option<usize>,
    /// Exclusive UTF-8 byte offset in the pinned blob.
    #[facet(args::named)]
    pub byte_end: Option<usize>,
    /// Prefill an unsaved edit with UTF-8 text from this file.
    #[facet(args::named)]
    pub body_file: Option<String>,
    /// Prefill an unsaved edit with UTF-8 text from stdin.
    #[facet(args::named, default)]
    pub body_stdin: bool,
    /// Use `session_revision` from `window show`. This tracks drafts and review progress.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowCommentArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let expected_session_revision = Revision::new(self.if_revision)?;
        let body = || {
            if self.body_file.is_some() || self.body_stdin {
                DraftBodyInput::read(self.body_file.as_deref(), self.body_stdin).map(Some)
            } else {
                Ok(None)
            }
        };
        let action = match (
            self.draft,
            self.path,
            self.side,
            self.blob_id,
            self.byte_start,
            self.byte_end,
        ) {
            (Some(draft), None, None, None, None, None) => EditorAction::Edit {
                draft_id: DraftId::parse(draft)?,
                expected_session_revision,
                body: body()?,
            },
            (None, Some(path), side, Some(blob_id), Some(start), Some(end)) => {
                EditorAction::Comment {
                    path: RepoRelativePath::parse(path)?,
                    side: side.unwrap_or_default(),
                    blob_id: BlobId::parse(blob_id)?,
                    byte_range: ByteRange::new(start, end)?,
                    expected_session_revision,
                    body: body()?,
                }
            }
            _ => {
                eyre::bail!(
                    "provide --draft by itself or all of --path --blob-id --byte-start --byte-end with optional --side"
                );
            }
        };
        Ok(CliOutput::facet(client.editor(&id, action).await?))
    }
}
