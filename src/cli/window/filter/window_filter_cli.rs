use crate::cli::output::CliOutput;
use crate::domain::FileChangeKind;
use crate::domain::FileFilter;
use crate::domain::ReviewStatus;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Filter the live changed files list. Omit the options to clear the filter.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowFilterArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Match all words against the current or previous path, ignoring case.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Limit to added, modified, renamed or deleted files.
    #[facet(args::named)]
    pub kind: Option<FileChangeKind>,
    /// Limit to pending or reviewed paths.
    #[facet(args::named)]
    pub status: Option<ReviewStatus>,
}

impl WindowFilterArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;

        Ok(CliOutput::facet(
            client
                .set_filter(
                    &id,
                    FileFilter {
                        query: self.query.unwrap_or_default(),
                        kind: self.kind,
                        status: self.status,
                    },
                )
                .await?,
        ))
    }
}
