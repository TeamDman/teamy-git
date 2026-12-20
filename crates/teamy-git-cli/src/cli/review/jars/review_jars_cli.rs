use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ReviewJarsOperation;
use crate::operations::ReviewJarsRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;
use teamy_cancellation::CancellationScope;

/// Compare two local JARs without executing their code.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ReviewJarsArgs {
    /// Older JAR on disk.
    #[facet(args::named)]
    pub base: String,
    /// Newer JAR on disk.
    #[facet(args::named)]
    pub head: String,
    /// Exact name from review pairs --jars, when both paths contain a * folder.
    #[facet(args::named)]
    pub pair: Option<String>,
    /// Optional ID for the saved comparison.
    #[facet(args::named)]
    pub session: Option<String>,
    /// View ID, defaulting to default.
    #[facet(args::named)]
    pub view: Option<String>,
}

impl ReviewJarsArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self, cancel: &CancellationScope) -> eyre::Result<CliOutput> {
        Ok(CliOutput::facet(ReviewJarsOperation::execute_with_scope(
            &SessionStore::new(AppHome::resolve()?),
            ReviewJarsRequest {
                base: self.base.into(),
                head: self.head.into(),
                pair: self.pair,
                session_id: self.session.map(SessionId::parse).transpose()?,
                view_id: self.view.map(ViewId::parse).transpose()?,
            },
            cancel,
        )?))
    }
}
