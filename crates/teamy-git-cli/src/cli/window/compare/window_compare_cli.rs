use crate::cli::output::CliOutput;
use crate::cli::session::compare::CompareFilterArgs;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::CompareAction;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Compare saved reviews in this window or open a selected version.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowCompareArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Saved session ID. Repeat for at least two different reviews.
    #[facet(args::named, default)]
    pub session: Vec<String>,
    #[facet(flatten)]
    pub filter: CompareFilterArgs,
    /// Select a matching destination path. Required with --open.
    #[facet(args::named)]
    pub path: Option<String>,
    /// Open the selected path in this saved session.
    #[facet(args::named)]
    pub open: Option<String>,
    /// Target view revision from `compare_picker.targets`. Required with --open.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Choose saved reviews. Use --query to filter by name or session ID.
    #[facet(args::named, default)]
    pub choose: bool,
    /// Close the comparison. With no switches, resume the last comparison.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowCompareArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let sessions = self
            .session
            .into_iter()
            .map(SessionId::parse)
            .collect::<eyre::Result<Vec<_>>>()?;
        let path = self.path.map(RepoRelativePath::parse).transpose()?;
        let filtered = self.filter.filters_changes();
        let plain = sessions.is_empty() && self.filter.query.is_none() && !filtered;
        let action = match (self.open, self.if_revision, self.choose, self.dismiss, path) {
            (Some(id), Some(rev), false, false, Some(path)) if plain => CompareAction::Open {
                session: SessionId::parse(id)?,
                path,
                expected_view_revision: Revision::new(rev)?,
            },
            (None, None, true, false, None) if !filtered => CompareAction::Choose {
                sessions,
                query: self.filter.query.unwrap_or_default(),
            },
            (None, None, false, true, None) if plain => CompareAction::Dismiss,
            (None, None, false, false, None) if plain => CompareAction::Resume,
            (None, None, false, false, path) => CompareAction::Run {
                sessions,
                filter: self.filter.into_filter()?,
                path,
            },
            _ => {
                eyre::bail!(
                    "Use --choose, repeated --session and filters, --open SESSION --path PATH --if-revision VIEW, or --dismiss."
                );
            }
        };
        Ok(CliOutput::facet(client.compare(&id, action).await?))
    }
}
