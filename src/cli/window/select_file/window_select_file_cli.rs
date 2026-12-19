use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Select a changed file.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowSelectFileArgs {
    /// Live window ID.
    #[facet(args::named)]
    pub window: String,
    /// Repository-relative file path.
    #[facet(args::named)]
    pub path: String,
    /// Expected live view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowSelectFileArgs {
    /// # Errors
    /// Returns validation and live window errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        Ok(CliOutput::facet(
            client
                .select_file(
                    &id,
                    RepoRelativePath::parse(self.path)?,
                    Revision::new(self.if_revision)?,
                )
                .await?,
        ))
    }
}
