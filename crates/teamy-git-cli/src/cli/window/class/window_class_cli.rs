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
    /// Expected live view revision.
    #[facet(args::named)]
    pub if_revision: u64,
    #[facet(flatten, default)]
    pub evidence: ClassSelectionArgs,
}

impl WindowClassArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        Ok(CliOutput::facet(
            client
                .select_class(
                    &id,
                    self.evidence.parse()?.unwrap_or_default(),
                    Revision::new(self.if_revision)?,
                )
                .await?,
        ))
    }
}
