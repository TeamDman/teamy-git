use crate::cli::output::CliOutput;
use crate::domain::FindOptions;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::FindAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Find literal text in the current source diff or rendered Markdown.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent CLI switches are validated into a single FindAction"
)]
pub struct WindowFindArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Single line of literal text.
    #[facet(args::named)]
    pub text: Option<String>,
    /// Match the letter case of the text.
    #[facet(args::named, default)]
    pub case_sensitive: bool,
    /// Skip matches inside longer identifiers.
    #[facet(args::named, default)]
    pub whole_word: bool,
    /// Move to the next or previous match.
    #[facet(args::named)]
    pub direction: Option<String>,
    /// Select a one-based match number.
    #[facet(args::named)]
    pub pick: Option<usize>,
    /// Close the find bar.
    #[facet(args::named, default)]
    pub dismiss: bool,
    /// Open or close the find bar, like the toolbar button.
    #[facet(args::named, default)]
    pub toggle: bool,
}

impl WindowFindArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        eyre::ensure!(
            self.text.is_some() || (!self.case_sensitive && !self.whole_word),
            "--case-sensitive and --whole-word require --text"
        );
        let action = if self.toggle {
            eyre::ensure!(
                self.text.is_none()
                    && self.direction.is_none()
                    && self.pick.is_none()
                    && !self.dismiss,
                "Use --toggle by itself."
            );
            FindAction::Toggle
        } else {
            match (
                self.text,
                self.direction.as_deref(),
                self.pick,
                self.dismiss,
            ) {
                (Some(text), None, None, false) => FindAction::Search(FindOptions {
                    text,
                    case_sensitive: self.case_sensitive,
                    whole_word: self.whole_word,
                }),
                (None, Some("next"), None, false) => FindAction::Next,
                (None, Some("previous"), None, false) => FindAction::Previous,
                (None, None, Some(number), false) if number > 0 => FindAction::Pick(number),
                (None, None, None, true) => FindAction::Dismiss,
                (None, None, None, false) => FindAction::Prompt,
                _ => {
                    eyre::bail!(
                        "Choose --text TEXT, --direction next or previous, --pick NUMBER, or --dismiss."
                    );
                }
            }
        };
        Ok(CliOutput::facet(client.find(&id, action).await?))
    }
}
