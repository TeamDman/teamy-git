use std::path::PathBuf;
use teamy_cancellation::CancellationScope;
use teamy_git_projects::ProjectQuery;
use teamy_git_projects::SourceSelection;

#[derive(Debug)]
pub struct RepoListOperation;

impl RepoListOperation {
    /// Return checkout candidates, leaving repository validation to the
    /// subsequent inspection. Indexed paths may be stale.
    /// # Errors
    /// Reports unavailable sources and cancellation.
    pub fn execute(
        roots: Vec<PathBuf>,
        query: &str,
        cancel: &CancellationScope,
    ) -> eyre::Result<Vec<String>> {
        let mut request = ProjectQuery::new(SourceSelection::resolve(None, false)?);
        request.roots = roots;
        let mut paths = request.checkout_paths(cancel)?;
        let matches = Self::predicate(query);
        paths.retain(|p| matches(p));
        Ok(paths)
    }

    /// Compile a project filter for reuse across rows.
    pub fn predicate(query: &str) -> impl Fn(&str) -> bool + use<> {
        let normalize = |s: &str| s.replace('\\', "/").replace('-', "_").to_lowercase();
        let terms = query.split_whitespace().map(normalize).collect::<Vec<_>>();
        move |path| {
            if terms.is_empty() {
                return true;
            }
            let key = normalize(path);
            terms.iter().all(|needle| key.contains(needle))
        }
    }
}
