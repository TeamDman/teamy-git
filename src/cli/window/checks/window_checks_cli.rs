use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::CheckAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_checks::ReviewTopic;

/// Inspect checks for the current file filters or jump to a numbered result.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowChecksArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Check only the selected file instead of the filtered list.
    #[facet(args::named, default)]
    pub current_file: bool,
    /// Also flag throw statements in entirely new files.
    #[facet(args::named, default)]
    pub include_new_throws: bool,
    /// Show just this topic. Numbers follow the unfiltered check list.
    #[facet(args::named)]
    pub topic: Option<ReviewTopic>,
    /// Ask local Julia which topic matches this text. No code is sent.
    #[facet(args::named)]
    pub focus: Option<String>,
    /// Jump to a visible check number.
    #[facet(args::named)]
    pub pick: Option<usize>,
    /// View revision required with --pick.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Close the check list.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowChecksArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let options = self.current_file
            || self.include_new_throws
            || self.topic.is_some()
            || self.focus.is_some();
        let action = match (self.pick, self.if_revision, self.dismiss) {
            (None, None, false) if self.topic.is_none() || self.focus.is_none() => {
                CheckAction::Open {
                    current_file: self.current_file,
                    include_new_throws: self.include_new_throws,
                    topic: self.topic,
                    focus: self.focus,
                }
            }
            (None, None, true) if !options => CheckAction::Dismiss,
            (Some(number), Some(revision), false) if number > 0 && !options => CheckAction::Pick {
                number,
                expected_view_revision: Revision::new(revision)?,
            },
            _ => {
                eyre::bail!(
                    "Choose a scope with --topic or --focus, use --pick NUMBER --if-revision VIEW, or use --dismiss."
                );
            }
        };
        Ok(CliOutput::facet(client.checks(&id, action).await?))
    }
}
