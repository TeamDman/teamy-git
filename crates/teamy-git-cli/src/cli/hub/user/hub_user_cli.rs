use super::set::HubUserSetArgs;
use super::show::HubUserShowArgs;
use crate::cli::output::CliOutput;
use crate::paths::AppHome;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_github::stars::StarStore;

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HubUserArgs {
    /// Local GitHub account preference.
    #[facet(args::subcommand)]
    pub command: HubUserCommand,
}

#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum HubUserCommand {
    /// Save the public GitHub login to use when --user is omitted.
    Set(HubUserSetArgs),
    /// Show the effective GitHub login and how it was selected.
    Show(HubUserShowArgs),
}

impl HubUserArgs {
    /// # Errors
    /// Returns local storage and login validation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let store = StarStore::new(&AppHome::resolve()?);
        let report = match self.command {
            HubUserCommand::Set(args) => args.invoke(&store).await?,
            HubUserCommand::Show(args) => args.invoke(&store)?,
        };
        Ok(CliOutput::hub_user(report))
    }
}
