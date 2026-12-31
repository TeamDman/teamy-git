use arbitrary::Arbitrary;
use facet::Facet;
use teamy_git_github::stars::HubUser;
use teamy_git_github::stars::StarStore;

/// Show the configured login, falling back to the last successful refresh.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
pub struct HubUserShowArgs;

impl HubUserShowArgs {
    /// # Errors
    /// Propagates errors reading the stored preference or fallback catalog.
    pub fn invoke(self, store: &StarStore) -> eyre::Result<HubUser> {
        store.show_user()
    }
}
