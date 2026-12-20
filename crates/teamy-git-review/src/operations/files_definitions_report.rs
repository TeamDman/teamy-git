use super::DefinitionMatch;
use super::DefinitionRecommendation;
use super::OperationError;
use crate::domain::ComparisonIdentity;
use crate::domain::DefinitionScope;
use crate::domain::DiffSide;
use crate::domain::RepoRelativePath;
use crate::domain::Revision;
use crate::domain::SessionId;
use crate::domain::StateProvenance;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct FilesDefinitionsReport {
    pub session_id: SessionId,
    pub session_revision: Revision,
    pub comparison: ComparisonIdentity,
    pub symbol: Option<String>,
    pub path: Option<RepoRelativePath>,
    pub files_searched: usize,
    /// The requested policy. Auto can finish in the changed files alone.
    #[facet(default)]
    pub scope: DefinitionScope,
    /// All paths, blobs and coordinates use this pin, including renamed files.
    #[facet(default)]
    pub side: DiffSide,
    #[facet(default)]
    pub searched_unchanged: bool,
    /// Supported unchanged sources skipped because they could not be previewed.
    #[facet(default)]
    pub skipped_unchanged: usize,
    #[facet(default, skip_serializing_if = Option::is_none)]
    pub recommendation: Option<DefinitionRecommendation>,
    /// Before filtering the outline. Positions and picks use the filtered order.
    #[facet(default)]
    pub total_count: usize,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub outline_query: Option<String>,
    pub definitions: Vec<DefinitionMatch>,
    pub provenance: StateProvenance,
}

impl FilesDefinitionsReport {
    pub const QUERY_LIMIT: usize = 256;

    /// # Errors
    /// Rejects unsupported input before loading an outline.
    pub fn validate_query(query: &str) -> Result<(), OperationError> {
        if query.chars().count() > Self::QUERY_LIMIT || query.chars().any(char::is_control) {
            return Err(OperationError::invalid(
                "Use up to 256 characters on a single line for the outline filter.",
            ));
        }
        Ok(())
    }

    /// Match each word anywhere in the displayed symbol, category or source branch.
    pub fn outline_filter(query: &str) -> impl Fn(&DefinitionMatch) -> bool {
        let terms: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
        move |hit| {
            if terms.is_empty() {
                return true;
            }
            let decl = &hit.declaration;
            let label = format!(
                "{} {} {}",
                decl.signature(),
                decl.kind.label(),
                decl.template_branch.as_deref().unwrap_or_default()
            )
            .to_lowercase();
            terms.iter().all(|term| label.contains(term))
        }
    }

    /// # Errors
    /// Rejects an invalid query or a report that is not an unfiltered file outline.
    pub fn filter_outline(&mut self, query: String) -> Result<(), OperationError> {
        if self.symbol.is_some() || self.path.is_none() || self.outline_query.is_some() {
            return Err(OperationError::invalid(
                "Use --query with a file --path and no --symbol.",
            ));
        }
        Self::validate_query(&query)?;
        self.definitions.retain(Self::outline_filter(&query));
        self.outline_query = Some(query);
        Ok(())
    }
}
