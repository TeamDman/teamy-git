use crate::CatalogueEntry;
use crate::DiscoveredProject;
use crate::MarkerEvidence;
use crate::MarkerKind;
use crate::ProjectQuery;
use crate::normalized_metadata_path;
use eyre::Context;
use std::collections::BTreeMap;
use std::fs::Metadata;
use std::fs::{self};
use std::path::Path;
use std::path::PathBuf;
use teamy_cancellation::CancellationScope;
use toml_edit::Document;

/// Multiple marker kinds can describe a single on-disk project.
#[derive(Debug, Default)]
pub(crate) struct MarkerGroup {
    pub dir: PathBuf,
    pub git: Option<PathBuf>,
    pub manifest: Option<PathBuf>,
}

impl MarkerGroup {
    pub fn collect(query: &ProjectQuery, cancel: &CancellationScope) -> eyre::Result<Vec<Self>> {
        cancel.bail_if_cancelled()?;
        let mut groups = BTreeMap::new();
        let paths = if query.roots.is_empty() {
            ProjectQuery::indexed_markers(cancel, "<.git> | <Cargo.toml>")?
        } else {
            query.walk_markers(cancel)?
        };
        for marker in paths {
            cancel.bail_if_cancelled()?;
            if !query.selection.accepts_indexed_path(&marker) {
                continue;
            }
            let Some(dir) = marker.parent() else { continue };
            let Some(name) = marker.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !name.eq_ignore_ascii_case(".git") && !name.eq_ignore_ascii_case("Cargo.toml") {
                continue;
            }
            let key = normalized_metadata_path(dir);
            let group = groups.entry(key).or_insert_with(|| Self {
                dir: dir.to_owned(),
                ..Self::default()
            });
            if name.eq_ignore_ascii_case(".git") {
                group.git = Some(marker);
            } else {
                group.manifest = Some(marker);
            }
        }
        Ok(groups.into_values().collect())
    }

    pub fn is_link(meta: &Metadata) -> bool {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            // Junctions and other reparse points may leave the selected root.
            meta.file_attributes() & 0x400 != 0
        }
        #[cfg(not(windows))]
        {
            meta.is_symlink()
        }
    }

    pub fn evidence(&self) -> Vec<MarkerEvidence> {
        let mut evidence = Vec::new();
        for path in [self.git.as_ref(), self.manifest.as_ref()]
            .into_iter()
            .flatten()
        {
            let Ok(meta) = fs::symlink_metadata(path) else {
                continue;
            };
            if Self::is_link(&meta) {
                continue;
            }
            let kind = if self.git.as_ref() == Some(path) {
                if meta.is_dir() {
                    MarkerKind::GitDirectory
                } else if meta.is_file() {
                    MarkerKind::GitFile
                } else {
                    continue;
                }
            } else if meta.is_file() {
                MarkerKind::CargoManifest
            } else {
                continue;
            };
            evidence.push(MarkerEvidence {
                kind,
                path: path.to_string_lossy().into_owned(),
            });
        }
        evidence
    }

    pub fn entry(&self, query: &ProjectQuery) -> Option<CatalogueEntry> {
        let name = self.dir.file_name()?.to_string_lossy().into_owned();
        let names_only =
            !query.names.is_empty() && query.authors.is_empty() && query.urls.is_empty();
        if names_only && self.manifest.is_none() && !query.name_matches(&name) {
            return None;
        }
        let markers = self.evidence();
        if markers.is_empty() {
            return None;
        }
        let mut project = DiscoveredProject {
            path_on_disk: self.dir.to_string_lossy().into_owned(),
            names: vec![name],
            ..DiscoveredProject::default()
        };
        let mut hints = Vec::new();
        let mut unknowns = Vec::new();
        if let Some(path) = &self.manifest
            && markers.iter().any(|m| m.kind == MarkerKind::CargoManifest)
            && Self::manifest(path, &mut project, &mut hints).is_err()
        {
            unknowns.push("Cargo metadata could not be read".into());
        }
        if names_only && !project.names.iter().any(|name| query.name_matches(name)) {
            return None;
        }
        Some(CatalogueEntry {
            project,
            markers,
            source_kind: String::new(),
            cache_kind: query.selection.cache_kind_lexical(&self.dir),
            repository_url_hints: hints,
            visibility: "unknown".into(),
            topology: Vec::new(),
            containing_checkout: None,
            unknowns,
        })
    }

    fn manifest(
        path: &Path,
        project: &mut DiscoveredProject,
        hints: &mut Vec<String>,
    ) -> eyre::Result<()> {
        let content = fs::read_to_string(path).wrap_err("reading Cargo manifest")?;
        let doc = Document::parse(content)?;
        let Some(package) = doc.get("package") else {
            return Ok(());
        };
        let string = |key: &str| {
            package
                .get(key)?
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        };
        if let Some(name) = string("name") {
            project.names.push(name.to_owned());
        }
        for key in ["repository", "homepage", "documentation"] {
            if let Some(url) = string(key) {
                project.add_url(url, key == "repository", hints);
            }
        }
        if let Some(authors) = package.get("authors").and_then(|item| item.as_array()) {
            project.authors.extend(
                authors
                    .iter()
                    .filter_map(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
            );
        }
        Ok(())
    }
}
