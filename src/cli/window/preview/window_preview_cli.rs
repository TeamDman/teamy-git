use crate::cli::output::CliOutput;
use crate::cli::view::render_mode::set::RenderModeArg;
use crate::domain::LineRange;
use crate::domain::RenderMode;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::PreviewAction as Action;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Open a reference at the review head or control the current preview.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowPreviewArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Repository-relative file to preview, including unchanged files.
    #[facet(args::named)]
    pub path: Option<String>,
    /// First line to focus, starting at one.
    #[facet(args::named)]
    pub line: Option<usize>,
    /// Last line to focus, inclusive.
    #[facet(args::named)]
    pub end_line: Option<usize>,
    /// Required for --path. Use the current view revision.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Change the open preview between source and rendered Markdown.
    #[facet(args::named)]
    pub mode: Option<RenderModeArg>,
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
            self.path.is_some() || self.line.is_none(),
            "--line requires --path"
        );
        eyre::ensure!(
            self.end_line.is_none() || self.line.is_some(),
            "--end-line requires --line"
        );
        let action = match (
            self.path,
            self.if_revision,
            self.mode,
            self.reveal,
            self.dismiss,
        ) {
            (Some(path), Some(rev), None, false, false) => Action::Open {
                path: RepoRelativePath::parse(path)?,
                lines: self
                    .line
                    .map(|first| LineRange::new(first, self.end_line.unwrap_or(first)))
                    .transpose()?,
                expected_view_revision: Revision::new(rev)?,
            },
            (None, None, Some(mode), false, false) => Action::SetMode(match mode {
                RenderModeArg::PlainSource => RenderMode::PlainSource,
                RenderModeArg::RenderedMarkdown => RenderMode::RenderedMarkdown,
            }),
            (None, None, None, true, false) => Action::Reveal,
            (None, None, None, false, true) => Action::Dismiss,
            _ => {
                eyre::bail!("choose --path with --if-revision, --mode, --reveal or --dismiss");
            }
        };
        Ok(CliOutput::facet(client.preview(&id, action).await?))
    }
}
