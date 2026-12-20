use crate::cli::output::CliOutput;
use crate::domain::DefinitionScope;
use crate::domain::DiffSide;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::DefinitionAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Look up an exact declaration, browse the current outline or jump to a result.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent CLI switches are validated into a single DefinitionAction"
)]
pub struct WindowDefinitionArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Exact identifier. Add --if-revision to follow a unique match.
    #[facet(args::named)]
    pub symbol: Option<String>,
    /// Use the merge base or head for an outline, search or prompt. Cursor lookup follows the selection.
    #[facet(args::named)]
    pub side: Option<DiffSide>,
    /// auto (changes first), changed, base or head. Use with --symbol or --at-cursor.
    #[facet(args::named)]
    pub scope: Option<DefinitionScope>,
    /// Return from a pinned preview to the selected definition.
    #[facet(args::named, default)]
    pub resume: bool,
    /// Look up the identifier at the current selection or line and column.
    #[facet(args::named, default)]
    pub at_cursor: bool,
    /// Ask local teamy-llm to compare open results with the source line on the selected side.
    #[facet(args::named, default)]
    pub rank: bool,
    /// List named declarations in the selected changed file.
    #[facet(args::named, default)]
    pub outline: bool,
    /// Narrow the file outline by words in a name, type list, category or template branch.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Jump to a one-based result in the open picker.
    #[facet(args::named)]
    pub pick: Option<usize>,
    /// Dismiss the picker without changing files.
    #[facet(args::named, default)]
    pub dismiss: bool,
    /// View revision for navigation, required with --pick.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
}

impl WindowDefinitionArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        eyre::ensure!(
            self.query.is_none() || self.outline,
            "Use --query with --outline."
        );
        let revision = self.if_revision.map(Revision::new).transpose()?;
        eyre::ensure!(
            self.scope.is_none() || self.at_cursor || self.symbol.is_some(),
            "Choose --scope with --symbol or --at-cursor."
        );
        let scope = self.scope.unwrap_or_default();
        eyre::ensure!(
            self.side.is_none()
                || !(self.at_cursor
                    || self.resume
                    || self.rank
                    || self.pick.is_some()
                    || self.dismiss),
            "Use --side with an outline, symbol or prompt. --at-cursor follows the selection."
        );
        let action = if self.resume {
            eyre::ensure!(
                self.symbol.is_none()
                    && !self.at_cursor
                    && !self.outline
                    && !self.rank
                    && self.pick.is_none()
                    && !self.dismiss
                    && revision.is_none(),
                "Use --resume alone to return from a pinned declaration."
            );
            DefinitionAction::Resume
        } else if self.at_cursor {
            eyre::ensure!(
                self.symbol.is_none()
                    && !self.outline
                    && self.pick.is_none()
                    && !self.dismiss
                    && !self.rank,
                "Use --at-cursor with optional --scope and --if-revision."
            );
            DefinitionAction::AtCursor {
                scope,
                jump_if_unique: revision,
            }
        } else if self.rank {
            eyre::ensure!(
                self.symbol.is_none()
                    && !self.outline
                    && self.pick.is_none()
                    && !self.dismiss
                    && revision.is_none(),
                "Use --rank alone with an open definition picker."
            );
            DefinitionAction::Rank
        } else {
            match (self.symbol, self.outline, self.pick, self.dismiss, revision) {
                (None, false, None, false, None) => {
                    self.side.map_or(DefinitionAction::Prompt, |side| {
                        DefinitionAction::PromptOn { side }
                    })
                }
                (Some(symbol), false, None, false, jump_if_unique) => DefinitionAction::Search {
                    side: self.side.or(scope.pinned_side()).unwrap_or_default(),
                    scope,
                    symbol,
                    jump_if_unique,
                },
                (None, true, None, false, None) => {
                    if self.side.is_none() && self.query.is_none() {
                        DefinitionAction::Outline
                    } else {
                        DefinitionAction::FilterOutline {
                            side: self.side,
                            query: self.query.unwrap_or_default(),
                        }
                    }
                }
                (None, false, Some(number), false, Some(expected_view_revision)) if number > 0 => {
                    DefinitionAction::Pick {
                        number,
                        expected_view_revision,
                    }
                }
                (None, false, None, true, None) => DefinitionAction::Dismiss,
                _ => {
                    eyre::bail!(
                        "use --symbol, --outline, --pick NUMBER --if-revision VIEW or --dismiss"
                    );
                }
            }
        };
        Ok(CliOutput::facet(client.definition(&id, action).await?))
    }
}
