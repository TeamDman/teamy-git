use crate::cli::output::CliOutput;
use crate::domain::ClassSelection;
use crate::domain::MethodCoverage;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::WindowId;
use crate::paths::AppHome;
use crate::window_ipc::CompareAction;
use crate::window_ipc::CompareMethodsAction as Action;
use crate::window_ipc::WindowIpcClient;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Explore changes to a selected class across JAR reviews in this window.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct WindowCompareMethodsArgs {
    /// Live window ID from window list.
    #[facet(args::named)]
    pub window: String,
    /// Check the selected class entry. Required to open a review.
    #[facet(args::named)]
    pub path: Option<String>,
    /// Filter changed methods by name, descriptor or evidence label.
    #[facet(args::named)]
    pub query: Option<String>,
    /// Methods changed in every review or in a subset.
    #[facet(args::named)]
    pub coverage: Option<MethodCoverage>,
    /// Select a changed overload or check it before opening. Requires --descriptor.
    #[facet(args::named)]
    pub method: Option<String>,
    /// Exact JVM method descriptor, including the return type.
    #[facet(args::named)]
    pub descriptor: Option<String>,
    /// Open this review at the selected method. Requires --path, --method, --descriptor and --if-revision.
    #[facet(args::named)]
    pub open: Option<String>,
    /// Target view revision from `compare_picker.targets`.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Return to the comparison results.
    #[facet(args::named, default)]
    pub dismiss: bool,
}

impl WindowCompareMethodsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub async fn invoke(self) -> eyre::Result<CliOutput> {
        let client = WindowIpcClient::new(AppHome::resolve()?);
        let id = WindowId::parse(self.window)?;
        let method =
            ClassSelection::parse(None, self.method, self.descriptor)?.and_then(|s| s.method);
        let path = self.path.map(RepoRelativePath::parse).transpose()?;
        let filtered = self.query.is_some() || self.coverage.is_some();
        let action = match (self.dismiss, self.open, self.if_revision, path, method) {
            (true, None, None, None, None) if !filtered => Action::Dismiss,
            (false, None, None, path, method) => Action::Show {
                path,
                method,
                query: self.query.unwrap_or_default(),
                coverage: self.coverage,
            },
            (false, Some(session), Some(rev), Some(path), Some(method)) if !filtered => {
                Action::Open {
                    session: SessionId::parse(session)?,
                    path,
                    method,
                    expected_view_revision: Revision::new(rev)?,
                }
            }
            _ => {
                eyre::bail!(
                    "Choose filters, --dismiss alone, or --open SESSION with --path, --method, --descriptor and --if-revision."
                );
            }
        };
        Ok(CliOutput::facet(
            client.compare(&id, CompareAction::Methods(action)).await?,
        ))
    }
}
