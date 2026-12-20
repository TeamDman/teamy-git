use crate::cli::files::ClassSelectionArgs;
use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Inspect a changed JVM class or select one changed method by name and descriptor.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowClassArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Expected live view revision. Required unless cancelling.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Stop pending Java source preparation and keep the current view.
    #[facet(args::named, default)]
    pub cancel: bool,
    #[facet(flatten, default)]
    pub evidence: ClassSelectionArgs,
}

impl WindowClassArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        let evidence = self.evidence.parse()?;
        let snapshot = if self.cancel {
            eyre::ensure!(
                self.if_revision.is_none() && evidence.is_none(),
                "Use --cancel without revision, class view or method options."
            );
            client.cancel_class(&id).await?
        } else {
            let expected = self.if_revision.ok_or_else(|| {
                eyre::eyre!("Choose a class view with --if-revision from window show.")
            })?;
            client
                .select_class(&id, evidence.unwrap_or_default(), Revision::new(expected)?)
                .await?
        };
        Ok(CliOutput::facet(snapshot))
    }
}
