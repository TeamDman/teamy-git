use super::draft_export_receipt::DraftExportReceipt;
use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::operations::DraftExportOperation;
use crate::operations::DraftExportRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Export saved private comments as Markdown without publishing.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct DraftExportArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Require this session revision.
    #[facet(args::named)]
    pub if_revision: Option<u64>,
    /// Include the selected quotes as fenced text.
    #[facet(args::named, default)]
    pub include_quotes: bool,
    /// Append previous or unverified comments in a separate section.
    #[facet(args::named, default)]
    pub include_stale: bool,
    /// Write Markdown to a new file and return only a receipt.
    #[facet(args::named)]
    pub out: Option<String>,
}

impl DraftExportArgs {
    /// # Errors
    /// Returns validation, session and new file creation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = DraftExportOperation::execute(
            &store,
            &DraftExportRequest {
                session_id: SessionId::parse(self.session)?,
                if_revision: self.if_revision.map(Revision::new).transpose()?,
                include_quotes: self.include_quotes,
                include_stale: self.include_stale,
            },
        )?;
        match self.out {
            Some(path) => Ok(CliOutput::facet(DraftExportReceipt::write(path, report)?)),
            None => Ok(CliOutput::draft_export(report)),
        }
    }
}
