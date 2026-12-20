use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::MethodAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use eyre::ensure;
use facet::Facet;
use figue as args;

/// Find changed methods in the selected JVM class by name, descriptor or change type.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowMethodsArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Filter the method list by one or more words.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Focus a method by its one-based position in files diff's class.methods.
    #[facet(args::named)]
    pub pick: Option<usize>,
    /// Return to all changed methods from the open picker.
    #[facet(args::named, default)]
    pub all: bool,
    /// Close the picker without changing the listing.
    #[facet(args::named, default)]
    pub dismiss: bool,
    /// Required with --pick or --all. Use the view revision from window show.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
}

impl WindowMethodsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let action = match (
            self.query,
            self.pick,
            self.all,
            self.dismiss,
            self.if_revision,
        ) {
            (query, None, false, false, None) => MethodAction::Open {
                query: query.unwrap_or_default(),
            },
            (None, Some(number), false, false, Some(revision)) => {
                ensure!(number > 0, "Method numbers start at 1.");
                MethodAction::Pick {
                    number,
                    expected_view_revision: Revision::new(revision)?,
                }
            }
            (None, None, true, false, Some(revision)) => MethodAction::All {
                expected_view_revision: Revision::new(revision)?,
            },
            (None, None, false, true, None) => MethodAction::Dismiss,
            _ => {
                eyre::bail!(
                    "Use --query or --dismiss alone. Use --pick N or --all with --if-revision."
                );
            }
        };
        Ok(CliOutput::facet(client.methods(&id, action).await?))
    }
}
