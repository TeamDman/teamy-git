use crate::cli::files::FileFilterArgs;
use crate::cli::output::CliOutput;
use crate::domain::SessionId;
use crate::domain::ViewId;
use crate::operations::FilesTreeOperation;
use crate::operations::FilesTreeRequest;
use crate::paths::AppHome;
use crate::store::SessionStore;
use arbitrary::Arbitrary;
use facet::Facet;
use figue as args;

/// List changed folders and files with line counts and review progress.
#[derive(Arbitrary, Debug, Facet, PartialEq)]
#[facet(rename_all = "kebab-case")]
pub struct FilesTreeArgs {
    /// Saved session ID.
    #[facet(args::named)]
    pub session: String,
    /// Saved view ID (defaults to default).
    #[facet(args::named)]
    pub view: Option<String>,
    /// Expand every folder in the report without saving.
    #[facet(args::named, default)]
    pub all: bool,
    #[facet(flatten, default)]
    pub filter: FileFilterArgs,
    /// Skip this many visible rows.
    #[facet(args::named, default)]
    pub offset: usize,
    /// Maximum rows, 1 to 1000. Defaults to 100.
    #[facet(args::named)]
    pub limit: Option<usize>,
}

impl FilesTreeArgs {
    /// # Errors
    /// Returns validation and operation errors.
    pub fn invoke(self) -> eyre::Result<CliOutput> {
        let request = FilesTreeRequest {
            session_id: SessionId::parse(self.session)?,
            view_id: self
                .view
                .map(ViewId::parse)
                .transpose()?
                .unwrap_or_else(ViewId::default_view),
            filter: self.filter.into(),
            all: self.all,
            offset: self.offset,
            limit: self.limit.unwrap_or(100),
        };
        Ok(CliOutput::facet(FilesTreeOperation::execute(
            &SessionStore::new(AppHome::resolve()?),
            request,
        )?))
    }
}
