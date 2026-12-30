use super::actions::HotkeysActionsArgs;
use super::add::HotkeysAddArgs;
use super::defaults::HotkeysDefaultsArgs;
use super::list::HotkeysListArgs;
use super::overrides::HotkeysOverridesArgs;
use super::remove::HotkeysRemoveArgs;
use super::reset::HotkeysResetArgs;
use super::set::HotkeysSetArgs;
use crate::cli::output::CliOutput;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HotkeysArgs {
    /// Action to perform.
    #[facet(args::subcommand)]
    pub command: HotkeysCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum HotkeysCommand {
    /// List stable action IDs, current labels, contexts and supported keys.
    Actions(HotkeysActionsArgs),
    /// Show effective bindings, origins, configuration path and revision.
    List(HotkeysListArgs),
    /// Show built-in bindings without reading user overrides.
    Defaults(HotkeysDefaultsArgs),
    /// Print the validated user keybindings JSON.
    Overrides(HotkeysOverridesArgs),
    /// Replace every binding for an action, or change just --replace.
    Set(HotkeysSetArgs),
    /// Add an alternate key without removing existing bindings.
    Add(HotkeysAddArgs),
    /// Remove one key or unbind the entire action when --key is omitted.
    Remove(HotkeysRemoveArgs),
    /// Restore defaults for --action or discard all overrides with --all.
    Reset(HotkeysResetArgs),
}

impl HotkeysArgs {
    /// # Errors
    /// Returns argument, validation, and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        match self.command {
            HotkeysCommand::Actions(args) => args.invoke(),
            HotkeysCommand::List(args) => args.invoke(),
            HotkeysCommand::Defaults(args) => args.invoke(),
            HotkeysCommand::Overrides(args) => args.invoke(),
            HotkeysCommand::Set(args) => args.invoke(),
            HotkeysCommand::Add(args) => args.invoke(),
            HotkeysCommand::Remove(args) => args.invoke(),
            HotkeysCommand::Reset(args) => args.invoke(),
        }
    }
}
