use crate::cli::output::CliOutput;
use crate::domain::DiffSide;
use crate::domain::LineRange;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::domain::WordWrap;
use crate::paths::AppHome;
use crate::window_ipc::PreviewAction as Action;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Open a reference on either side or control the current preview.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowPreviewArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Side of the file to open with --path. Base reads the merge base. Defaults to head.
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// Repository-relative file to preview, including unchanged files.
    #[facet(args::named)]
    pub path: Option<String>,
    /// First line to focus, starting at one. Omit --path to jump in the current reference.
    #[facet(args::named)]
    pub line: Option<usize>,
    /// Last line to focus, inclusive.
    #[facet(args::named)]
    pub end_line: Option<usize>,
    /// Required for --path. Use the current view revision.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Document mode (rendered-markdown, plain-source or split-markdown).
    #[facet(args::named)]
    pub mode: Option<RenderMode>,
    /// Open Both in a Markdown reference with this share for source (25 to 75).
    #[facet(args::named)]
    pub source_percent: Option<u8>,
    /// Wrap this reference's source lines (auto for Markdown, on or off).
    #[facet(args::named)]
    pub wrap: Option<WordWrap>,
    /// Recenter the currently cited lines.
    #[facet(args::named, default)]
    pub reveal: bool,
    /// Return to the review.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowPreviewArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        eyre::ensure!(
            self.end_line.is_none() || self.line.is_some(),
            "--end-line requires --line"
        );
        eyre::ensure!(
            self.path.is_some() || self.side.is_none(),
            "Use --side with --path."
        );
        let lines = self
            .line
            .map(|first| LineRange::new(first, self.end_line.unwrap_or(first)))
            .transpose()?;
        if let Some(percent) = self.source_percent {
            eyre::ensure!(
                self.path.is_none()
                    && self.if_revision.is_none()
                    && lines.is_none()
                    && self.mode.is_none()
                    && self.wrap.is_none()
                    && !self.reveal
                    && !self.dismiss,
                "Use --source-percent on its own with an open Markdown reference."
            );
            return Ok(CliOutput::facet(
                client
                    .preview(&id, Action::SetSourcePercent(percent))
                    .await?,
            ));
        }
        let action = match (
            self.path,
            self.if_revision,
            lines,
            self.mode,
            self.wrap,
            self.reveal,
            self.dismiss,
        ) {
            (Some(path), Some(rev), lines, None, None, false, false) => Action::Open {
                path: RepoRelativePath::parse(path)?,
                side: self.side.unwrap_or_default(),
                lines,
                expected_view_revision: Revision::new(rev)?,
            },
            (None, None, Some(range), None, None, false, false) => Action::GoTo(range),
            (None, None, None, Some(mode), None, false, false) => Action::SetMode(mode),
            (None, None, None, None, Some(wrap), false, false) => Action::SetWrap(wrap),
            (None, None, None, None, None, true, false) => Action::Reveal,
            (None, None, None, None, None, false, true) => Action::Dismiss,
            _ => {
                eyre::bail!(
                    "choose --path with --if-revision, --line, --mode, --source-percent, --wrap, --reveal or --dismiss"
                );
            }
        };
        Ok(CliOutput::facet(client.preview(&id, action).await?))
    }
}
