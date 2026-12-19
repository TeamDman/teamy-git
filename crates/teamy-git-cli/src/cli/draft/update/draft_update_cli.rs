use crate::cli::draft_body_input::DraftBodyInput;
use crate::cli::output::CliOutput;
use crate::domain::DraftId;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::DraftUpdateOperation;
use crate::operations::DraftUpdateRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Replace a draft body using exactly one body source.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct DraftUpdateArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Draft ID.
    #[facet(args::named)]
    pub draft: String,
    /// Read UTF-8 text from this file instead of stdin.
    #[facet(args::named)]
    pub body_file: Option<String>,
    /// Read UTF-8 text from stdin instead of a file.
    #[facet(args::named, default)]
    pub body_stdin: bool,
    /// Expected session revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl DraftUpdateArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = DraftUpdateOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<DraftUpdateRequest> {
        Ok(DraftUpdateRequest {
            session_id: SessionId::parse(self.session)?,
            draft_id: DraftId::parse(self.draft)?,
            body: DraftBodyInput::read(self.body_file.as_deref(), self.body_stdin)?,
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}
