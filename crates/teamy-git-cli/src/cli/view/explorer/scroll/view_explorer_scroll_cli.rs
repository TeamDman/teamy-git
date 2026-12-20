use crate::cli::output::CliOutput;
use crate::domain::ExplorerAction;
use crate::domain::ExplorerAnchor;
use crate::domain::ExplorerScroll;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::ViewExplorerOperation;
use crate::operations::ViewExplorerRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// Scroll a saved Explorer without opening a file.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ViewExplorerScrollArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// View ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    /// Choose one relative or absolute destination.
    #[facet(flatten, default)]
    pub options: ExplorerScrollOptions,
    /// Expected view revision.
    #[facet(args::named)]
    pub if_revision: u64,
}

impl ViewExplorerScrollArgs {
    /// # Errors
    /// Returns an error if the command fails.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let store = SessionStore::new(AppHome::resolve()?);
        let report = ViewExplorerOperation::execute(&store, &self.into_request()?)?;
        Ok(CliOutput::facet(report))
    }

    fn into_request(self) -> eyre::Result<ViewExplorerRequest> {
        Ok(ViewExplorerRequest {
            session_id: SessionId::parse(self.session)?,
            view_id: self
                .view
                .map(ViewId::parse)
                .transpose()?
                .unwrap_or_else(ViewId::default_view),
            action: self.options.action()?,
            expected_revision: Revision::new(self.if_revision)?,
        })
    }
}

#[derive(Arbitrary, Debug, Default, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct ExplorerScrollOptions {
    /// Move by a signed row count. Negative values move toward the start.
    #[facet(args::named)]
    pub rows: Option<i32>,
    /// Place this file at the top if there is enough content below it.
    #[facet(args::named)]
    pub to: Option<String>,
    /// Target a folder by its full path in the expanded tree.
    #[facet(args::named)]
    pub folder: Option<String>,
}

impl ExplorerScrollOptions {
    /// # Errors
    /// Requires one destination and valid relative paths.
    pub fn action(self) -> eyre::Result<ExplorerAction> {
        let scroll = match (self.rows, self.to, self.folder) {
            (Some(delta), None, None) if delta != 0 => ExplorerScroll::Rows(delta),
            (None, Some(path), None) => ExplorerScroll::To(ExplorerAnchor {
                path: RepoRelativePath::parse(path)?,
                folder: false,
            }),
            (None, None, Some(path)) => ExplorerScroll::To(ExplorerAnchor {
                path: RepoRelativePath::parse(path)?,
                folder: true,
            }),
            _ => {
                eyre::bail!("Choose a nonzero --rows count, --to file or --folder path.");
            }
        };
        Ok(ExplorerAction::Scroll(scroll))
    }
}
