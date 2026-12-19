use super::RenderModeArg;
use crate::cli::output::CliOutput;
use crate::domain::RenderMode;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ViewSetRenderModeOperation;
use crate::operations::ViewSetRenderModeRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Choose how to display documents.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewRenderModeSetArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    /// Document mode (rendered-markdown or plain-source).
    #[facet(args::named)]
    pub mode: RenderModeArg,
    /// Expected view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl ViewRenderModeSetArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = ViewSetRenderModeOperation::execute(&store, self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<ViewSetRenderModeRequest> {
        Ok(ViewSetRenderModeRequest {
            session_id: SessionId::parse(self.session)?,
            view_id: self
                .view
                .map(ViewId::parse)
                .transpose()?
                .unwrap_or_else(ViewId::default_view),
            render_mode: match self.mode {
                RenderModeArg::RenderedMarkdown => RenderMode::RenderedMarkdown,
                RenderModeArg::PlainSource => RenderMode::PlainSource,
            },
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}
