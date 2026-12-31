use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_git_github::stars::HubUser;
use teamy_git_github::stars::StarStore;
use teamy_git_github::stars::StarUser;

/// Choose a default login offline. No credentials or network access are required.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct HubUserSetArgs {
    /// Public GitHub login, for example `TeamDman`.
    #[facet(args::positional)]
    pub username: String,
}

impl HubUserSetArgs {
    /// # Errors
    /// Rejects invalid logins and propagates preference write errors.
    pub async fn invoke(self, store: &StarStore) -> eyre::Result<HubUser> {
        store.set_user(StarUser::parse(&self.username)?).await
    }
}
