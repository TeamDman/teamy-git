use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::Revision;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Mark changed paths reviewed or pending in a pinned session.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowMarkArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Changed file path. Repeat to mark several files at once.
    #[facet(args::named, default)]
    pub path: Vec<String>,
    /// Local review status, reviewed or pending.
    #[facet(args::named)]
    pub status: ReviewStatus,
    /// Current session revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl WindowMarkArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let paths = self
            .path
            .into_iter()
            .map(RepoRelativePath::parse)
            .collect::<eyre::Result<Vec<_>>>()?;
        eyre::ensure!(!paths.is_empty(), "provide at least one --path");
        let expected_revision = Revision::new(self.if_revision)?;
        Ok(CliOutput::facet(
            client
                .mark(&id, paths, self.status, expected_revision)
                .await?,
        ))
    }
}
