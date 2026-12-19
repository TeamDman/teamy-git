use super::LayoutSettingsArgs;
use crate::cli::output::CliOutput;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ViewLayoutOperation;
use crate::operations::ViewLayoutRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Set preferred pane sizes as percentages of the available space.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewLayoutSetArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    /// Choose which panes to resize.
    #[facet(flatten)]
    pub options: LayoutSettingsArgs,
    /// Expected view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl ViewLayoutSetArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = ViewLayoutOperation::execute(&store, &self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<ViewLayoutRequest> {
        Ok(ViewLayoutRequest {
            session_id: SessionId::parse(self.session)?,
            view_id: self
                .view
                .map(ViewId::parse)
                .transpose()?
                .unwrap_or_else(ViewId::default_view),
            update: self.options.update()?,
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}
