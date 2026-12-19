//! Local project discovery and checkout metadata. Read-only by design.
//! The catalogue format and Cargo cache handling are adapted from
//! TeamDman/locate-git-projects-on-my-computer under MPL-2.0.
mod cargo_cache_kind;
pub use cargo_cache_kind::CargoCacheKind;
mod source_selection;
pub use source_selection::SourceSelection;
pub use source_selection::normalized_metadata_path;

mod marker_evidence;
pub use marker_evidence::MarkerEvidence;
mod marker_kind;
pub use marker_kind::MarkerKind;
mod git_topology;
pub use git_topology::GitTopology;
mod catalogue;
pub use catalogue::Catalogue;
mod catalogue_provenance;
pub use catalogue_provenance::CatalogueProvenance;
mod catalogue_coverage;
pub use catalogue_coverage::CatalogueCoverage;
mod catalogue_entry;
pub use catalogue_entry::CatalogueEntry;
mod discovered_project;
pub use discovered_project::DiscoveredProject;
mod project_query;
pub use project_query::ProjectQuery;
mod marker_group;
pub(crate) use marker_group::MarkerGroup;
mod discovery;
mod marker_scan;

mod git_project;
pub(crate) use git_project::GitProject;
