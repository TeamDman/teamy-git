use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ExplorerPage;
use crate::operations::ExplorerRange;
use crate::operations::ExplorerRowsOperation;
use crate::operations::ViewShowRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Read saved rows in Explorer order. A saved view has no live viewport.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewExplorerRowsArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Saved view ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    #[facet(flatten, default)]
    pub page: ExplorerPageArgs,
}

#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ExplorerPageArgs {
    /// Expanded rows (default) or only those in a live viewport.
    #[facet(args::named)]
    pub range: Option<ExplorerRange>,
    /// Skip this many rows in the requested range.
    #[facet(args::named, default)]
    pub offset: usize,
    /// Maximum rows, 1 to 1000. Defaults to 100.
    #[facet(args::named)]
    pub limit: Option<usize>,
}

impl From<ExplorerPageArgs> for ExplorerPage {
    fn from(args: ExplorerPageArgs) -> Self {
        Self {
            range: args.range.unwrap_or_default(),
            offset: args.offset,
            limit: args.limit.unwrap_or(100),
        }
    }
}

impl ViewExplorerRowsArgs {
    /// # Errors
    /// Returns validation, saved view and comparison errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let request = ViewShowRequest {
            session_id: SessionId::parse(self.session)?,
            view_id: self
                .view
                .map(ViewId::parse)
                .transpose()?
                .unwrap_or_else(ViewId::default_view),
        };
        Ok(CliOutput::facet(ExplorerRowsOperation::execute(
            &SessionStore::new(AppHome::resolve()?),
            request,
            self.page.into(),
        )?))
    }
}
