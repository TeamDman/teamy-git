use crate::cli::output::CliOutput;
use crate::cli::view::diff::set::DiffSettingsArgs;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use crate::domain::SourceTarget;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::CompareAction;
use crate::window_ipc::VariantAction as Action;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Compare two pinned versions of the selected path in Compare reviews.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowVariantsArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Check that this changed path is still selected when opening.
    #[facet(args::named)]
    pub path: Option<String>,
    /// Review to use for the left column. Supply together with --right.
    #[facet(args::named)]
    pub left: Option<String>,
    /// Review to use for the right column. Omit both to compare the first two changes.
    #[facet(args::named)]
    pub right: Option<String>,
    /// Compare both heads or both merge bases.
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// Exchange the two versions.
    #[facet(args::named, default)]
    pub swap: bool,
    /// Go to a line in the left version.
    #[facet(args::named)]
    pub left_line: Option<usize>,
    /// Go to a line in the right version.
    #[facet(args::named)]
    pub right_line: Option<usize>,
    /// One-based Unicode scalar column within the chosen line.
    #[facet(args::named)]
    pub column: Option<usize>,
    /// Go to change number N, next or previous.
    #[facet(args::named)]
    pub change: Option<String>,
    /// Expand a folded block containing this line in the right version.
    #[facet(args::named)]
    pub expand: Option<usize>,
    /// Adjust the transient diff layout.
    #[facet(flatten)]
    pub options: DiffSettingsArgs,
    /// Return to the same filtered results and path.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowVariantsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let choose = self.path.is_some()
            || self.left.is_some()
            || self.right.is_some()
            || self.side.is_some();
        let settings = self.options.layout.is_some()
            || self.options.wrap.is_some()
            || self.options.eol.is_some()
            || self.options.context.is_some()
            || self.options.full;
        let ops = [
            choose,
            settings,
            self.swap,
            self.left_line.is_some(),
            self.right_line.is_some(),
            self.change.is_some(),
            self.expand.is_some(),
            self.dismiss,
        ];
        eyre::ensure!(
            ops.into_iter().filter(|v| *v).count() <= 1,
            "Choose only one of version selection, swap, navigation, expansion, settings or dismissal."
        );
        eyre::ensure!(
            self.column.is_none() || self.left_line.is_some() || self.right_line.is_some(),
            "--column needs --left-line or --right-line"
        );
        let action = if settings {
            Action::Set(self.options.update()?)
        } else if self.dismiss {
            Action::Dismiss
        } else if self.swap {
            Action::Swap
        } else if let Some(n) = self.left_line {
            Action::Jump(SourceTarget::line(DiffSide::Base, n, self.column))
        } else if let Some(n) = self.right_line {
            Action::Jump(SourceTarget::line(DiffSide::Head, n, self.column))
        } else if let Some(change) = self.change {
            Action::Jump(SourceTarget::change(&change)?)
        } else if let Some(right_line) = self.expand {
            Action::Expand { right_line }
        } else {
            eyre::ensure!(
                self.left.is_some() == self.right.is_some(),
                "Supply --left and --right together."
            );
            Action::Show {
                path: self.path.map(RepoRelativePath::parse).transpose()?,
                left: self.left.map(SessionId::parse).transpose()?,
                right: self.right.map(SessionId::parse).transpose()?,
                side: self.side,
            }
        };
        Ok(CliOutput::facet(
            client.compare(&id, CompareAction::Variants(action)).await?,
        ))
    }
}
