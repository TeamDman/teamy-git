use crate::cli::output::CliOutput;
use std::pin::Pin;
use teamy_cancellation::CancellationScope;
use teamy_git_github::stars::StarQuery;
use teamy_git_github::stars::StarStore;

/// The executable owns terminal input and screen restoration. Library callers
/// and explicit output formats use the ordinary one-shot command path.
pub type StarsTerminal = for<'a> fn(
    StarStore,
    StarAction,
    &'a CancellationScope,
) -> Pin<Box<dyn Future<Output = eyre::Result<CliOutput>> + 'a>>;

#[derive(Debug)]
pub enum StarAction {
    List {
        query: StarQuery,
        offline: bool,
    },
    Refresh {
        query: StarQuery,
        max_pages: Option<u32>,
        resume: bool,
    },
}

impl StarAction {
    /// # Errors
    /// Propagates local catalog, request and validation errors.
    pub async fn execute(
        self,
        store: &StarStore,
        cancel: &CancellationScope,
    ) -> eyre::Result<CliOutput> {
        match self {
            Self::List { query, .. } => Ok(CliOutput::stars(store.list(&query)?)),
            Self::Refresh {
                query,
                max_pages,
                resume,
            } => {
                let receipt = if resume {
                    store.resume(&query, max_pages, cancel).await?
                } else {
                    store.refresh(&query, max_pages, cancel).await?
                };
                Ok(CliOutput::star_refresh(receipt))
            }
        }
    }
}
