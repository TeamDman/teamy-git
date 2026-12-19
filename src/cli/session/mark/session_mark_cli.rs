use crate::cli::output::CliOutput;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewStatus;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::SessionMarkOperation;
use crate::operations::SessionMarkRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Mark changed paths reviewed or pending in a pinned session.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct SessionMarkArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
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

impl SessionMarkArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let paths = self
            .path
            .into_iter()
            .map(RepoRelativePath::parse)
            .collect::<eyre::Result<Vec<_>>>()?;
        eyre::ensure!(!paths.is_empty(), "provide at least one --path");
        let expected_revision = Revision::new(self.if_revision)?;
        Ok(CliOutput::facet(SessionMarkOperation::execute(
            &SessionStore::new(AppHome::resolve()?),
            SessionMarkRequest {
                session_id: SessionId::parse(self.session)?,
                paths,
                status: self.status,
                expected_revision,
            },
        )?))
    }
}
