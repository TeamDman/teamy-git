use crate::document::SourceDiff;
use crate::domain::BlobId;
use crate::domain::DiffLine;
use crate::domain::DiffSide;
use crate::domain::FolderPair;
use crate::domain::LineEnding;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewSource;
use crate::git_review::GitReviewReader;
use eyre::Context;
use eyre::Result;
use eyre::bail;
use eyre::ensure;
use facet::Facet;
use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs::File;
use std::fs::{self};
use std::io::ErrorKind;
use std::io::Read;
use std::mem;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::runtime::Builder;
use tokio::time::timeout;

const LOCK_FILE: &str = "sfm-toolchain.lock.json";
const PROJECTIONS_CATALOG: &str = "platform/minecraft/projections.json";
const PROJECTIONS_DIR: &str = "platform/minecraft/projections";
const MAX_FILE: u64 = 2 * 1024 * 1024;
const MAX_REPLY: u64 = 8 * 1024 * 1024;
const MAX_STDERR: u64 = 64 * 1024;
const MAX_ERROR_EXCERPT_CHARS: usize = 3_000;
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(30);
const REBUILD_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SfmQuery {
    pub source: ReviewSource,
    pub side: DiffSide,
    pub file: RepoRelativePath,
    pub version: CallerVersion,
    pub line: usize,
    pub column: usize,
    pub symbol: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CallerVersion {
    Pinned(BlobId),
    Live(String),
}

#[derive(Debug)]
pub(super) struct SfmPreview {
    pub path: String,
    pub first_line: u64,
    pub declaration_line: u64,
    pub lines: Vec<DiffLine>,
    pub source_hash: String,
    pub candidate_only: bool,
}

#[derive(Debug, Facet)]
struct Reply {
    schema: String,
    outcome: String,
    definitions: Vec<Definition>,
}

#[derive(Debug, Facet)]
struct Definition {
    declaration_span: Span,
    #[facet(default)]
    symbol: Option<Symbol>,
    #[facet(default)]
    confidence: Option<String>,
}

#[derive(Debug, Facet)]
struct Symbol {
    qualified_name: String,
    #[facet(default)]
    name: Option<String>,
    #[facet(default)]
    descriptor: Option<String>,
}

#[derive(Debug, Facet)]
struct ProjectionsCatalog {
    projections: BTreeMap<String, ProjectionCatalogEntry>,
}

#[derive(Debug, Facet)]
struct ProjectionCatalogEntry {
    #[facet(default)]
    minecraft_version: Option<String>,
}

#[derive(Debug)]
pub(super) struct SfmCandidates {
    root: PathBuf,
    definitions: Vec<Definition>,
    name_only: bool,
}

#[derive(Debug)]
struct ResolvedProjection {
    root: PathBuf,
    canonical_root: PathBuf,
    file: RepoRelativePath,
    lock_path: PathBuf,
    lock_bytes: Vec<u8>,
    env_var: &'static str,
}

enum CallerMatcher {
    Bytes(Vec<u8>),
    Hash(String),
}

impl CallerMatcher {
    fn from_query(query: &SfmQuery) -> Result<Self> {
        match &query.version {
            CallerVersion::Pinned(blob) => Ok(Self::Bytes(
                GitReviewReader::open_source(&query.source)?
                    .read_blob_bytes(blob)
                    .wrap_err_with(|| {
                        format!(
                            "Could not read pinned snapshot blob '{}' for '{}'",
                            blob.as_str(),
                            query.file
                        )
                    })?,
            )),
            CallerVersion::Live(hash) => Ok(Self::Hash(hash.clone())),
        }
    }

    fn matches(&self, bytes: &[u8]) -> bool {
        match self {
            Self::Bytes(expected) => bytes == expected.as_slice(),
            Self::Hash(expected) => matches_source_hash(bytes, expected),
        }
    }
}

enum DirInspection {
    Found {
        root: PathBuf,
        canonical_root: PathBuf,
        file: RepoRelativePath,
        lock_path: PathBuf,
        lock_bytes: Vec<u8>,
    },
    MissingLock {
        canonical_dir: PathBuf,
        searched_paths: Vec<PathBuf>,
        src_prefixed_file: Option<RepoRelativePath>,
    },
}

struct SfmProcessOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    stderr_truncated: bool,
}

pub(super) fn is_sfm_java_source_path(source: &ReviewSource, file: &RepoRelativePath) -> bool {
    let Some(pair) = &source.folders else {
        return false;
    };
    if file.extension() != Some("java") {
        return false;
    }
    if file.as_str().starts_with("src/") {
        return true;
    }
    source_relative_without_src(file.as_str()).is_some()
        && (path_ends_with_src(&pair.base) || path_ends_with_src(&pair.head))
}

impl SfmCandidates {
    pub(super) fn len(&self) -> usize {
        self.definitions.len()
    }

    pub(super) fn rows(&self) -> impl Iterator<Item = (String, String, u64, bool)> + '_ {
        self.definitions.iter().map(|d| {
            let span = &d.declaration_span;
            let path = span
                .report_path
                .as_deref()
                .or(span.path.as_deref())
                .unwrap_or("(no source)");
            let signature = d.symbol.as_ref().map_or_else(
                || path.to_owned(),
                |s| {
                    let descriptor = s.descriptor.as_deref().unwrap_or_default();
                    if s.qualified_name.ends_with(descriptor) {
                        s.qualified_name.clone()
                    } else {
                        format!("{}{descriptor}", s.qualified_name)
                    }
                },
            );
            (
                signature,
                path.to_owned(),
                span.start_line,
                self.uncertain(d),
            )
        })
    }

    fn uncertain(&self, definition: &Definition) -> bool {
        self.name_only || !matches!(definition.confidence.as_deref(), Some("resolved" | "exact"))
    }

    pub(super) fn preview(&self, index: usize) -> Result<SfmPreview> {
        let d = self
            .definitions
            .get(index)
            .ok_or_else(|| eyre::eyre!("Invalid declaration number"))?;
        read_preview(&self.root, &d.declaration_span, self.uncertain(d))
    }
}

#[derive(Debug, Facet)]
struct Span {
    #[facet(default)]
    report_path: Option<String>,
    #[facet(default)]
    path: Option<String>,
    source_hash: String,
    start_line: u64,
    end_line: u64,
}

impl SfmQuery {
    fn override_env_var(&self) -> &'static str {
        match self.side {
            DiffSide::Base => "TEAMY_GIT_SFM_BASE_PROJECT",
            DiffSide::Head => "TEAMY_GIT_SFM_HEAD_PROJECT",
        }
    }

    fn resolve_projection(
        &self,
        override_root: Option<&Path>,
        caller_matcher: Option<&CallerMatcher>,
    ) -> Result<ResolvedProjection> {
        let pair = self
            .source
            .folders
            .as_ref()
            .ok_or_else(|| eyre::eyre!("Open an SFM folder review first."))?;
        let env_var = self.override_env_var();
        if self.side == DiffSide::Base
            && let Some(pin) = &pair.base_git
        {
            bail!(
                "Base side is a pinned Git revision ('{}'), not a live SFM projection folder. Switch to the candidate (head) side or use Symbols (Ctrl+T) for pinned declarations.",
                pin.revision
            );
        }
        let folder = match self.side {
            DiffSide::Base => &pair.base,
            DiffSide::Head => &pair.head,
        };
        let reviewed_path = Path::new(folder);
        ensure!(
            reviewed_path.is_absolute(),
            "Reviewed SFM folder path '{}' must be absolute.",
            reviewed_path.display()
        );

        if let Some(override_path) = override_root {
            return resolve_explicit_override(env_var, override_path, reviewed_path, &self.file);
        }

        self.resolve_reviewed_projection(pair, reviewed_path, env_var, caller_matcher)
    }

    fn resolve_reviewed_projection(
        &self,
        pair: &FolderPair,
        reviewed_path: &Path,
        env_var: &'static str,
        caller_matcher: Option<&CallerMatcher>,
    ) -> Result<ResolvedProjection> {
        match inspect_projection_dir(reviewed_path, &self.file) {
            Ok(DirInspection::Found {
                root,
                canonical_root,
                file,
                lock_path,
                lock_bytes,
            }) => {
                if !is_catalog_projection_root(&canonical_root)
                    && let Some(matcher) = caller_matcher
                    && let Some(resolved) = resolve_from_review_checkout(
                        pair,
                        self.side,
                        &canonical_root,
                        &file,
                        Some(&lock_bytes),
                        matcher,
                        env_var,
                    )?
                {
                    return Ok(resolved);
                }
                Ok(ResolvedProjection {
                    root: strip_windows_verbatim(&root),
                    canonical_root,
                    file,
                    lock_path,
                    lock_bytes,
                    env_var,
                })
            }
            Ok(DirInspection::MissingLock {
                canonical_dir,
                searched_paths,
                src_prefixed_file,
            }) => {
                let candidate_file =
                    src_prefixed_file.unwrap_or_else(|| ensure_src_prefix_if_known(&self.file));
                if let Some(matcher) = caller_matcher
                    && let Some(resolved) = resolve_from_review_checkout(
                        pair,
                        self.side,
                        &canonical_dir,
                        &candidate_file,
                        None,
                        matcher,
                        env_var,
                    )?
                {
                    return Ok(resolved);
                }
                bail!(
                    "Missing SFM toolchain lock file (`{LOCK_FILE}`) for '{}'.\nSearched:\n{}\nThis review side appears to be a temporary snapshot, `src`-only copy, or non-SFM folder without `{LOCK_FILE}`.\nOpen the complete generated SFM projection folder inside an SFM checkout, set {env_var} to that folder, or use Symbols (Ctrl+T) for pinned declarations.",
                    display_path(&canonical_dir),
                    format_searched_paths(&searched_paths)
                );
            }
            Err(error) => {
                let candidate_file = ensure_src_prefix_if_known(&self.file);
                if let Some(matcher) = caller_matcher
                    && let Some(resolved) = resolve_from_review_checkout(
                        pair,
                        self.side,
                        reviewed_path,
                        &candidate_file,
                        None,
                        matcher,
                        env_var,
                    )?
                {
                    return Ok(resolved);
                }
                bail!(
                    "Review source folder '{}' is unavailable: {error:#}\nIf this review was created from a temporary snapshot that was deleted or moved, set {env_var} to the generated SFM projection folder inside your SFM checkout, or use Symbols (Ctrl+T) for pinned declarations.",
                    reviewed_path.display()
                );
            }
        }
    }

    pub(super) fn rebuild_index(&self) -> Result<()> {
        let override_root = env::var_os(self.override_env_var()).map(PathBuf::from);
        self.rebuild_index_with_overrides(override_root.as_deref(), None)
    }

    fn rebuild_index_with_overrides(
        &self,
        override_root: Option<&Path>,
        binary: Option<&Path>,
    ) -> Result<()> {
        let matcher = CallerMatcher::from_query(self).ok();
        let resolved = self.resolve_projection(override_root, matcher.as_ref())?;
        let bin = match binary {
            Some(path) => path.to_path_buf(),
            None => sfm_binary(&resolved.canonical_root)?,
        };
        let runtime = Builder::new_current_thread().enable_all().build()?;
        let output = runtime.block_on(async {
            timeout(
                REBUILD_TIMEOUT,
                run_sfm_report(&bin, &resolved.root, &["index", "refresh"], &[]),
            )
            .await
            .wrap_err_with(|| {
                format!(
                    "SFM index rebuild timed out after {}s for '{}'.",
                    REBUILD_TIMEOUT.as_secs(),
                    display_path(&resolved.root)
                )
            })?
        })?;
        ensure!(
            output.status.success(),
            "{}",
            format_sfm_failure(
                "SFM index rebuild",
                &resolved.root,
                &output,
                resolved.env_var
            )
        );
        ensure!(
            !output.stdout.is_empty(),
            "{}",
            format_empty_report_failure("SFM index rebuild", &resolved.root, &output)
        );
        ensure!(
            read_small(&resolved.lock_path)? == resolved.lock_bytes,
            "The SFM toolchain lock '{}' changed during the rebuild; reopen the review.",
            display_path(&resolved.lock_path)
        );
        Ok(())
    }

    pub(super) fn resolve(&self) -> Result<SfmCandidates> {
        let override_root = env::var_os(self.override_env_var()).map(PathBuf::from);
        self.resolve_with_overrides(override_root.as_deref(), None)
    }

    fn resolve_with_overrides(
        &self,
        override_root: Option<&Path>,
        binary: Option<&Path>,
    ) -> Result<SfmCandidates> {
        let matcher = CallerMatcher::from_query(self)?;
        let resolved = self.resolve_projection(override_root, Some(&matcher))?;
        let caller = contained(&resolved.canonical_root, resolved.file.as_str())?;
        let caller_before = read_small(&caller)?;
        if !matcher.matches(&caller_before) {
            match &self.version {
                CallerVersion::Pinned(_) => {
                    bail!(
                        "Live file '{}' differs from the reviewed snapshot bytes; refresh the comparison before looking up '{}'.",
                        display_path(&caller),
                        self.symbol
                    );
                }
                CallerVersion::Live(_) => {
                    bail!(
                        "Live source '{}' changed since this definition tab was opened; reopen its definition.",
                        display_path(&caller)
                    );
                }
            }
        }
        let (root_id, relative) = source_relative(resolved.file.as_str()).ok_or_else(|| {
            eyre::eyre!(
                "File '{}' is outside the supported SFM Java source sets (src/main/java, src/test/java, src/gametest/java, src/datagen/java, src/generated/java).",
                resolved.file
            )
        })?;
        let bin = match binary {
            Some(path) => path.to_path_buf(),
            None => sfm_binary(&resolved.canonical_root)?,
        };
        let (definitions, name_only) =
            self.query_sfm_symbols(&bin, &resolved, root_id, relative)?;
        ensure!(
            read_small(&caller)? == caller_before
                && read_small(&resolved.lock_path)? == resolved.lock_bytes,
            "The SFM projection '{}' changed during lookup; retry or refresh the comparison.",
            display_path(&resolved.root)
        );
        ensure!(
            !definitions.is_empty(),
            "SFM found no declarations matching '{}' at {}:{} in '{}'.",
            self.symbol,
            resolved.file,
            self.line,
            display_path(&resolved.root)
        );
        Ok(SfmCandidates {
            root: resolved.canonical_root,
            definitions,
            name_only,
        })
    }

    fn query_sfm_symbols(
        &self,
        bin: &Path,
        resolved: &ResolvedProjection,
        root_id: &str,
        relative: &str,
    ) -> Result<(Vec<Definition>, bool)> {
        let runtime = Builder::new_current_thread().enable_all().build()?;
        runtime.block_on(async {
            timeout(LOOKUP_TIMEOUT, async {
                let line = self.line.to_string();
                let column = self.column.to_string();
                let position = run_sfm(
                    bin,
                    &resolved.root,
                    resolved.env_var,
                    "show-definition",
                    &[
                        "--source-root-id",
                        root_id,
                        "--source-path",
                        relative,
                        "--line",
                        &line,
                        "--column",
                        &column,
                    ],
                )
                .await?;
                ensure!(
                    position.schema == "sfm.definition-at-position-result/3",
                    "SFM returned an unsupported definition schema '{}' (expected 'sfm.definition-at-position-result/3').",
                    position.schema
                );
                if !position.definitions.is_empty() {
                    return Ok((position.definitions, false));
                }
                ensure!(
                    matches!(
                        position.outcome.as_str(),
                        "no-symbol" | "unresolved" | "ambiguous"
                    ),
                    "SFM did not return a navigable definition for '{}' ({}).",
                    self.symbol,
                    position.outcome
                );
                // A declaration search is deliberately not a typed jump. Never
                // choose a declaration if the name is repeated or overloaded.
                let mut definitions = Vec::new();
                for pattern in declaration_patterns(&self.symbol) {
                    let listed = run_sfm(bin, &resolved.root, resolved.env_var, "list", &[&pattern])
                        .await?;
                    ensure!(
                        listed.schema == "sfm.symbol-list/1",
                        "SFM returned an unexpected declaration list schema '{}' (expected 'sfm.symbol-list/1').",
                        listed.schema
                    );
                    definitions.extend(listed.definitions.into_iter().filter(|definition| {
                        definition.symbol.as_ref().is_some_and(|identity| {
                            identity
                                .name
                                .as_deref()
                                .is_some_and(|name| name == self.symbol)
                        })
                    }));
                }
                Ok((definitions, true))
            })
            .await
            .wrap_err_with(|| {
                format!(
                    "SFM definition lookup timed out after {}s for '{}' in '{}'.",
                    LOOKUP_TIMEOUT.as_secs(),
                    self.symbol,
                    display_path(&resolved.root)
                )
            })?
        })
    }
}

fn resolve_explicit_override(
    env_var: &'static str,
    override_path: &Path,
    reviewed_path: &Path,
    file: &RepoRelativePath,
) -> Result<ResolvedProjection> {
    ensure!(
        !override_path.as_os_str().is_empty(),
        "{env_var} is set but empty; point it at an absolute SFM projection folder or unset it."
    );
    ensure!(
        override_path.is_absolute(),
        "{env_var} ('{}') must be an absolute path.",
        override_path.display()
    );
    let inspection = inspect_projection_dir(override_path, file).wrap_err_with(|| {
        format!(
            "{env_var} folder '{}' is unavailable",
            override_path.display()
        )
    })?;
    match inspection {
        DirInspection::Found {
            root,
            canonical_root,
            file,
            lock_path,
            lock_bytes,
        } => {
            if let Ok(DirInspection::Found {
                lock_path: reviewed_lock_path,
                lock_bytes: reviewed_lock,
                ..
            }) = inspect_projection_dir(reviewed_path, &file)
            {
                ensure!(
                    lock_bytes == reviewed_lock,
                    "SFM toolchain lock mismatch: {env_var} lock '{}' differs from reviewed projection lock '{}'.",
                    display_path(&lock_path),
                    display_path(&reviewed_lock_path)
                );
            }
            Ok(ResolvedProjection {
                root: strip_windows_verbatim(&root),
                canonical_root,
                file,
                lock_path,
                lock_bytes,
                env_var,
            })
        }
        DirInspection::MissingLock { searched_paths, .. } => {
            bail!(
                "Missing SFM toolchain lock file (`{LOCK_FILE}`) for {env_var} ('{}').\nSearched:\n{}\nPoint {env_var} at a complete generated SFM projection folder containing `{LOCK_FILE}`.",
                override_path.display(),
                format_searched_paths(&searched_paths)
            );
        }
    }
}

fn inspect_projection_dir(dir: &Path, file: &RepoRelativePath) -> Result<DirInspection> {
    let canonical_dir = dir
        .canonicalize()
        .wrap_err_with(|| format!("Cannot open '{}'", dir.display()))?;
    ensure!(
        canonical_dir.is_dir(),
        "Expected a directory at '{}'.",
        display_path(&canonical_dir)
    );
    if let Some(lock_path) = contained_if_exists(&canonical_dir, LOCK_FILE)? {
        let lock_bytes = read_small(&lock_path)?;
        return Ok(DirInspection::Found {
            root: dir.to_path_buf(),
            canonical_root: canonical_dir,
            file: file.clone(),
            lock_path,
            lock_bytes,
        });
    }
    let mut searched_paths = vec![canonical_dir.join(LOCK_FILE)];
    if canonical_dir
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("src"))
        && let Some(parent) = canonical_dir.parent()
    {
        let prefixed = ensure_src_prefix_if_known(file);
        if let Ok(canonical_parent) = parent.canonicalize() {
            searched_paths.push(canonical_parent.join(LOCK_FILE));
            if let Some(lock_path) = contained_if_exists(&canonical_parent, LOCK_FILE)? {
                let lock_bytes = read_small(&lock_path)?;
                return Ok(DirInspection::Found {
                    root: dir.parent().unwrap_or(parent).to_path_buf(),
                    canonical_root: canonical_parent,
                    file: prefixed,
                    lock_path,
                    lock_bytes,
                });
            }
        }
        return Ok(DirInspection::MissingLock {
            canonical_dir,
            searched_paths,
            src_prefixed_file: Some(prefixed),
        });
    }
    Ok(DirInspection::MissingLock {
        canonical_dir,
        searched_paths,
        src_prefixed_file: None,
    })
}

fn find_containing_checkout(path: &Path) -> Option<PathBuf> {
    let start = path
        .canonicalize()
        .ok()
        .unwrap_or_else(|| path.to_path_buf());
    start
        .ancestors()
        .find(|ancestor| ancestor.join(PROJECTIONS_CATALOG).is_file())
        .map(Path::to_path_buf)
}

fn read_catalog_keys(checkout: &Path) -> Result<Vec<String>> {
    let catalog_path = checkout.join(PROJECTIONS_CATALOG);
    let bytes = read_small(&catalog_path)?;
    let text = String::from_utf8(bytes).wrap_err_with(|| {
        format!(
            "SFM projections catalog '{}' is not valid UTF-8",
            display_path(&catalog_path)
        )
    })?;
    let catalog: ProjectionsCatalog = facet_json::from_str(&text).wrap_err_with(|| {
        format!(
            "Could not parse SFM projections catalog '{}'",
            display_path(&catalog_path)
        )
    })?;
    Ok(catalog.projections.into_keys().collect())
}

fn is_catalog_projection_root(canonical_root: &Path) -> bool {
    let Some(checkout) = find_containing_checkout(canonical_root) else {
        return false;
    };
    let Ok(keys) = read_catalog_keys(&checkout) else {
        return false;
    };
    let projections_root = checkout.join(PROJECTIONS_DIR);
    keys.iter().any(|key| {
        let mut candidate = projections_root.clone();
        for part in key.split('/') {
            candidate.push(part);
        }
        candidate
            .canonicalize()
            .is_ok_and(|resolved| resolved == canonical_root)
    })
}

fn path_matches_projection_key(path: &Path, key: &str) -> bool {
    let mut components: Vec<String> = path
        .components()
        .filter_map(|component| match component {
            Component::Normal(segment) => Some(segment.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if components
        .last()
        .is_some_and(|segment| segment.eq_ignore_ascii_case("src"))
    {
        components.pop();
    }
    let key_parts: Vec<&str> = key.split('/').filter(|part| !part.is_empty()).collect();
    if key_parts.is_empty() || components.len() < key_parts.len() {
        return false;
    }
    let tail = &components[components.len() - key_parts.len()..];
    tail.iter().zip(key_parts.iter()).all(|(actual, expected)| {
        if cfg!(windows) {
            actual.eq_ignore_ascii_case(expected)
        } else {
            actual == expected
        }
    })
}

fn resolve_from_review_checkout(
    pair: &FolderPair,
    side: DiffSide,
    reviewed_path: &Path,
    file: &RepoRelativePath,
    reviewed_lock: Option<&[u8]>,
    caller_matcher: &CallerMatcher,
    env_var: &'static str,
) -> Result<Option<ResolvedProjection>> {
    let other_path = match side {
        DiffSide::Base => Path::new(&pair.head),
        DiffSide::Head => Path::new(&pair.base),
    };
    let mut checkouts = Vec::new();
    for candidate in [reviewed_path, other_path] {
        if let Some(checkout) = find_containing_checkout(candidate)
            && !checkouts.contains(&checkout)
        {
            checkouts.push(checkout);
        }
    }
    for checkout in checkouts {
        let Ok(keys) = read_catalog_keys(&checkout) else {
            continue;
        };
        let projections_root = checkout.join(PROJECTIONS_DIR);
        let mut matches = Vec::new();
        for key in keys {
            let mut candidate_dir = projections_root.clone();
            for part in key.split('/') {
                candidate_dir.push(part);
            }
            let Ok(canonical_dir) = candidate_dir.canonicalize() else {
                continue;
            };
            let Ok(Some(lock_path)) = contained_if_exists(&canonical_dir, LOCK_FILE) else {
                continue;
            };
            let Ok(lock_bytes) = read_small(&lock_path) else {
                continue;
            };
            if let Some(expected_lock) = reviewed_lock
                && lock_bytes.as_slice() != expected_lock
            {
                continue;
            }
            let Ok(Some(caller_path)) = contained_if_exists(&canonical_dir, file.as_str()) else {
                continue;
            };
            let Ok(caller_bytes) = read_small(&caller_path) else {
                continue;
            };
            if !caller_matcher.matches(&caller_bytes) {
                continue;
            }
            matches.push((
                key,
                ResolvedProjection {
                    root: strip_windows_verbatim(&canonical_dir),
                    canonical_root: canonical_dir,
                    file: file.clone(),
                    lock_path,
                    lock_bytes,
                    env_var,
                },
            ));
        }
        if matches.len() == 1 {
            return Ok(matches.pop().map(|(_, resolved)| resolved));
        }
        if matches.len() > 1 {
            let mut suffix_matches: Vec<_> = matches
                .iter()
                .enumerate()
                .filter(|(_, (key, _))| path_matches_projection_key(reviewed_path, key))
                .map(|(index, _)| index)
                .collect();
            if suffix_matches.len() == 1
                && let Some(index) = suffix_matches.pop()
            {
                return Ok(Some(matches.swap_remove(index).1));
            }
            let keys: Vec<&str> = matches.iter().map(|(key, _)| key.as_str()).collect();
            bail!(
                "Snapshot folder '{}' matches multiple live SFM projections in '{}': {}. Set {env_var} to choose the exact projection folder.",
                display_path(reviewed_path),
                display_path(&checkout),
                keys.join(", ")
            );
        }
    }
    Ok(None)
}

fn ensure_src_prefix_if_known(file: &RepoRelativePath) -> RepoRelativePath {
    if file.as_str().starts_with("src/") || source_relative_without_src(file.as_str()).is_none() {
        return file.clone();
    }
    RepoRelativePath::parse(format!("src/{file}")).unwrap_or_else(|_| file.clone())
}

fn path_ends_with_src(raw: &str) -> bool {
    Path::new(raw)
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("src"))
}

fn declaration_patterns(symbol: &str) -> [String; 2] {
    // SFM's canonical selector appends the JVM descriptor to a method name;
    // an exact suffix is sufficient only for types, fields and untyped members.
    [format!("* {symbol}(*)*"), format!("*{symbol}")]
}

fn is_java_file_path(relative: &str) -> bool {
    Path::new(relative)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("java"))
}

fn source_relative(path: &str) -> Option<(&'static str, &str)> {
    for (prefix, root) in [
        ("src/main/java/", "declared-main"),
        ("src/test/java/", "declared-test"),
        ("src/gametest/java/", "declared-gametest"),
        ("src/datagen/java/", "declared-datagen"),
        ("src/generated/java/", "declared-generated"),
    ] {
        if let Some(relative) = path.strip_prefix(prefix)
            && is_java_file_path(relative)
        {
            return Some((root, relative));
        }
    }
    None
}

fn source_relative_without_src(path: &str) -> Option<(&'static str, &str)> {
    for (prefix, root) in [
        ("main/java/", "declared-main"),
        ("test/java/", "declared-test"),
        ("gametest/java/", "declared-gametest"),
        ("datagen/java/", "declared-datagen"),
        ("generated/java/", "declared-generated"),
    ] {
        if let Some(relative) = path.strip_prefix(prefix)
            && is_java_file_path(relative)
        {
            return Some((root, relative));
        }
    }
    None
}

fn strip_windows_verbatim(path: &Path) -> PathBuf {
    #[cfg(windows)]
    if let Some(raw) = path.to_str()
        && let Some(stripped) = raw.strip_prefix(r"\\?\")
        && !stripped.starts_with(r"UNC\")
    {
        return PathBuf::from(stripped);
    }
    path.to_path_buf()
}

fn display_path(path: &Path) -> String {
    strip_windows_verbatim(path).display().to_string()
}

fn format_searched_paths(paths: &[PathBuf]) -> String {
    let mut out = String::new();
    for (index, path) in paths.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let _ = write!(out, "  - {}", display_path(path));
    }
    out
}

fn contained_if_exists(root: &Path, path: &str) -> Result<Option<PathBuf>> {
    let relative = RepoRelativePath::parse(path)?;
    let candidate = root.join(relative.as_str());
    match candidate.canonicalize() {
        Ok(target) => {
            ensure!(
                target.starts_with(root) && target.is_file(),
                "'{}' is not a regular file inside SFM projection '{}'.",
                display_path(&candidate),
                display_path(root)
            );
            Ok(Some(target))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).wrap_err_with(|| {
            format!(
                "Cannot access '{}' inside SFM projection '{}'",
                display_path(&candidate),
                display_path(root)
            )
        }),
    }
}

fn contained(root: &Path, path: &str) -> Result<PathBuf> {
    let relative = RepoRelativePath::parse(path)?;
    let candidate = root.join(relative.as_str());
    let target = candidate.canonicalize().wrap_err_with(|| {
        format!(
            "File '{}' is unavailable inside SFM projection '{}'",
            display_path(&candidate),
            display_path(root)
        )
    })?;
    ensure!(
        target.starts_with(root) && target.is_file(),
        "File '{}' is not a regular file inside SFM projection '{}'.",
        display_path(&candidate),
        display_path(root)
    );
    Ok(target)
}

fn read_small(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .wrap_err_with(|| format!("Could not open '{}'", display_path(path)))?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .wrap_err_with(|| format!("Could not read '{}'", display_path(path)))?;
    ensure!(
        u64::try_from(bytes.len())? <= MAX_FILE,
        "File '{}' exceeds the {MAX_FILE}-byte preview size limit.",
        display_path(path)
    );
    Ok(bytes)
}

fn matches_source_hash(bytes: &[u8], hash: &str) -> bool {
    hash == format!("blake3:{}", blake3::hash(bytes))
}

fn read_preview(root: &Path, span: &Span, candidate_only: bool) -> Result<SfmPreview> {
    let path = span
        .report_path
        .as_deref()
        .or(span.path.as_deref())
        .ok_or_else(|| eyre::eyre!("SFM did not identify a local source path."))?;
    ensure!(
        source_relative(path).is_some(),
        "Definition '{}' is outside the selected SFM projection's local Java source sets; dependency source previews are not supported yet.",
        path
    );
    let bytes = read_small(&contained(root, path)?)?;
    ensure!(
        matches_source_hash(&bytes, &span.source_hash),
        "Definition source '{}' changed after SFM resolved it.",
        path
    );
    let source = String::from_utf8(bytes)
        .wrap_err_with(|| format!("Definition source '{path}' is not valid UTF-8"))?;
    let first_line = span.start_line.saturating_sub(3).max(1);
    ensure!(
        span.start_line != 0 && span.end_line >= span.start_line,
        "SFM returned an invalid source span ({}..={}) for '{path}'.",
        span.start_line,
        span.end_line
    );
    let end = span
        .end_line
        .saturating_add(3)
        .min(span.start_line.saturating_add(72));
    let repo_path = RepoRelativePath::parse(path)?;
    let mut syntax = SourceDiff::source_tokens(&repo_path, &source);
    let lines = source
        .lines()
        .enumerate()
        .skip(usize::try_from(first_line - 1)?)
        .take(usize::try_from(end - first_line + 1)?)
        .map(|(index, line)| {
            let line = line.chars().take(360).collect::<String>();
            let mut spans = syntax.get_mut(index).map_or_default(mem::take);
            spans.retain(|span| span.bytes.end <= line.len());
            DiffLine {
                base_line: None,
                head_line: Some(index + 1),
                base_bytes: None,
                head_bytes: None,
                text: line,
                ending: LineEnding::Lf,
                base_ending: None,
                syntax: spans,
                inline: None,
            }
        })
        .collect::<Vec<_>>();
    ensure!(
        !lines.is_empty(),
        "SFM returned line {} beyond the end of '{path}'.",
        span.start_line
    );
    Ok(SfmPreview {
        path: path.into(),
        first_line,
        declaration_line: span.start_line,
        lines,
        source_hash: span.source_hash.clone(),
        candidate_only,
    })
}

fn sfm_binary(root: &Path) -> Result<PathBuf> {
    let name = if cfg!(windows) { "sfm.exe" } else { "sfm" };
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .filter_map(|dir| fs::canonicalize(dir.join(name)).ok())
        .find(|candidate| candidate.is_file() && !candidate.starts_with(root))
        .ok_or_else(|| {
            eyre::eyre!("Install the SFM CLI (`{name}`) on PATH to resolve SFM Java definitions.")
        })
}

fn format_exit_status(status: ExitStatus) -> String {
    status
        .code()
        .map_or_else(|| status.to_string(), |code| format!("exit code {code}"))
}

fn clean_diagnostic_output(bytes: &[u8], truncated: bool) -> Option<String> {
    let raw = String::from_utf8_lossy(bytes);
    let mut lines: Vec<&str> = raw.lines().map(str::trim_end).collect();
    while lines.last().is_some_and(|line| {
        let trimmed = line.trim();
        trimmed.is_empty()
            || trimmed.starts_with("Backtrace omitted.")
            || trimmed.starts_with("Run with RUST_BACKTRACE=")
    }) {
        lines.pop();
    }
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    if lines.is_empty() {
        return None;
    }
    let joined = lines.join("\n");
    let mut result: String = joined.chars().take(MAX_ERROR_EXCERPT_CHARS).collect();
    if truncated || joined.chars().count() > MAX_ERROR_EXCERPT_CHARS {
        result.push_str("\n(output truncated)");
    }
    Some(result)
}

fn format_sfm_failure(
    command_label: &str,
    root: &Path,
    output: &SfmProcessOutput,
    env_var: &str,
) -> String {
    let exit_status = format_exit_status(output.status);
    let mut message = format!(
        "{command_label} failed ({exit_status}) for project root '{}'.",
        display_path(root)
    );
    let stderr = clean_diagnostic_output(&output.stderr, output.stderr_truncated);
    let stdout = clean_diagnostic_output(&output.stdout, false);
    if let Some(err_text) = &stderr {
        let _ = write!(message, "\nStderr:\n{err_text}");
    }
    if let Some(out_text) = &stdout {
        let _ = write!(message, "\nStdout:\n{out_text}");
    }
    if stderr.is_none() && stdout.is_none() {
        message.push_str("\nSFM produced no stderr or stdout output.");
    }
    if stderr
        .as_deref()
        .is_some_and(|text| text.contains("projections catalog"))
    {
        let _ = write!(
            message,
            "\nHint: '{}' is outside or not registered in an SFM checkout's `{PROJECTIONS_CATALOG}` catalog (for example, a temporary snapshot or exported copy). Set {env_var} to the generated projection folder inside your SFM checkout, or open the review from that folder.",
            display_path(root)
        );
    }
    message
}

fn format_empty_report_failure(
    command_label: &str,
    root: &Path,
    output: &SfmProcessOutput,
) -> String {
    let exit_status = format_exit_status(output.status);
    let mut message = format!(
        "{command_label} returned no symbol report ({exit_status}) for project root '{}'.",
        display_path(root)
    );
    if let Some(err_text) = clean_diagnostic_output(&output.stderr, output.stderr_truncated) {
        let _ = write!(message, "\nStderr:\n{err_text}");
    }
    message
}

async fn run_sfm(
    bin: &Path,
    root: &Path,
    env_var: &str,
    verb: &str,
    args: &[&str],
) -> Result<Reply> {
    let label = format!("SFM `symbol {verb}`");
    let output = run_sfm_report(bin, root, &[verb], args).await?;
    ensure!(
        output.status.success(),
        "{}",
        format_sfm_failure(&label, root, &output, env_var)
    );
    ensure!(
        !output.stdout.is_empty(),
        "{}",
        format_empty_report_failure(&label, root, &output)
    );
    let text = String::from_utf8(output.stdout).wrap_err_with(|| {
        format!(
            "{label} returned non-UTF-8 output for project root '{}'",
            display_path(root)
        )
    })?;
    facet_json::from_str(&text).wrap_err_with(|| {
        let excerpt: String = text.trim().chars().take(400).collect();
        format!(
            "{label} returned an incompatible symbol report for project root '{}' (stdout: {excerpt})",
            display_path(root)
        )
    })
}

async fn run_sfm_report(
    bin: &Path,
    root: &Path,
    verbs: &[&str],
    args: &[&str],
) -> Result<SfmProcessOutput> {
    let mut command = Command::new(bin);
    command
        .args(["--output-format", "json", "--log-filter", "error", "symbol"])
        .args(verbs)
        .arg("--project-root")
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command.spawn().wrap_err_with(|| {
        format!(
            "Could not start SFM CLI '{}' for project root '{}'",
            display_path(bin),
            display_path(root)
        )
    })?;
    let stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| eyre::eyre!("SFM stdout pipe is unavailable"))?;
    let stderr_pipe = child
        .stderr
        .take()
        .ok_or_else(|| eyre::eyre!("SFM stderr pipe is unavailable"))?;
    let read_stdout = async {
        let mut bytes = Vec::new();
        stdout_pipe
            .take(MAX_REPLY + 1)
            .read_to_end(&mut bytes)
            .await
            .map(|_| bytes)
    };
    let read_stderr = async {
        let mut bytes = Vec::new();
        stderr_pipe
            .take(MAX_STDERR + 1)
            .read_to_end(&mut bytes)
            .await
            .map(|_| bytes)
    };
    let (stdout_res, stderr_res) = tokio::join!(read_stdout, read_stderr);
    let stdout = stdout_res.wrap_err("Failed reading SFM stdout")?;
    let mut stderr = stderr_res.wrap_err("Failed reading SFM stderr")?;
    let status = child
        .wait()
        .await
        .wrap_err("Failed waiting for SFM process exit")?;
    ensure!(
        u64::try_from(stdout.len())? <= MAX_REPLY,
        "SFM reply exceeded the {MAX_REPLY}-byte size limit for project root '{}'.",
        display_path(root)
    );
    let stderr_truncated = u64::try_from(stderr.len())? > MAX_STDERR;
    if stderr_truncated {
        stderr.truncate(usize::try_from(MAX_STDERR)?);
    }
    Ok(SfmProcessOutput {
        status,
        stdout,
        stderr,
        stderr_truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_query(base: &Path, head: &Path, side: DiffSide, file: &str, body: &str) -> SfmQuery {
        SfmQuery {
            source: ReviewSource {
                repo_path: "fixture".into(),
                remote_url: None,
                pr_number: None,
                folders: Some(FolderPair {
                    base: base.display().to_string(),
                    head: head.display().to_string(),
                    base_git: None,
                }),
                jars: None,
            },
            side,
            file: RepoRelativePath::parse(file).unwrap(),
            version: CallerVersion::Live(format!("blake3:{}", blake3::hash(body.as_bytes()))),
            line: 2,
            column: 10,
            symbol: "helper".into(),
        }
    }

    fn write_fake_sfm(dir: &Path, name: &str, script_body: &str) -> PathBuf {
        #[cfg(windows)]
        {
            let path = dir.join(format!("{name}.cmd"));
            fs::write(&path, format!("@echo off\r\n{script_body}\r\n")).unwrap();
            path
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = dir.join(name);
            fs::write(&path, format!("#!/bin/sh\n{script_body}\n")).unwrap();
            let mut perms = fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&path, perms).unwrap();
            path
        }
    }

    #[test]
    fn overload_lookup_includes_the_descriptor_suffix() {
        assert_eq!(
            declaration_patterns("setBlock"),
            ["* setBlock(*)*", "*setBlock"]
        );
    }

    #[test]
    fn projected_source_sets_are_explicit() {
        assert_eq!(
            source_relative("src/gametest/java/a/B.java"),
            Some(("declared-gametest", "a/B.java"))
        );
        assert_eq!(
            source_relative("build/generated-src/antlr/main/B.java"),
            None
        );
    }

    #[test]
    fn missing_toolchain_lock_reports_exact_searched_paths_and_remedy() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("base-snap");
        let head = dir.path().join("head-snap");
        fs::create_dir_all(base.join("src/main/java")).unwrap();
        fs::create_dir_all(head.join("src/main/java")).unwrap();
        let body = "class Example {\n  void run() { helper(); }\n}\n";
        fs::write(head.join("src/main/java/Example.java"), body).unwrap();

        let query = folder_query(
            &base,
            &head,
            DiffSide::Head,
            "src/main/java/Example.java",
            body,
        );
        let error = format!(
            "{:#}",
            query.resolve_with_overrides(None, None).unwrap_err()
        );
        assert!(error.contains("sfm-toolchain.lock.json"), "{error}");
        assert!(
            error.contains(&display_path(&head.canonicalize().unwrap().join(LOCK_FILE))),
            "{error}"
        );
        assert!(error.contains("TEAMY_GIT_SFM_HEAD_PROJECT"), "{error}");
    }

    #[test]
    fn src_subfolder_review_resolves_parent_projection_and_lock() {
        let dir = tempfile::tempdir().unwrap();
        let base_proj = dir.path().join("base-proj");
        let head_proj = dir.path().join("head-proj");
        fs::create_dir_all(base_proj.join("src/main/java")).unwrap();
        fs::create_dir_all(head_proj.join("src/main/java")).unwrap();
        fs::write(head_proj.join(LOCK_FILE), r#"{"schema_version":4}"#).unwrap();
        let body = "class Example {\n  void run() { helper(); }\n}\n";
        fs::write(head_proj.join("src/main/java/Example.java"), body).unwrap();

        let query = folder_query(
            &base_proj.join("src"),
            &head_proj.join("src"),
            DiffSide::Head,
            "main/java/Example.java",
            body,
        );
        assert!(is_sfm_java_source_path(&query.source, &query.file));
        let matcher = CallerMatcher::from_query(&query).unwrap();
        let resolved = query.resolve_projection(None, Some(&matcher)).unwrap();
        assert_eq!(resolved.canonical_root, head_proj.canonicalize().unwrap());
        assert_eq!(resolved.file.as_str(), "src/main/java/Example.java");
    }

    #[test]
    fn temp_snapshot_copy_resolves_unique_projection_from_review_checkout_catalog() {
        let dir = tempfile::tempdir().unwrap();
        let checkout = dir.path().join("sfm-checkout");
        let base_proj = checkout.join("platform/minecraft/projections/sfm-4.35.0/mc-1.21.1");
        let head_proj = checkout.join("platform/minecraft/projections/sfm-dev/mc-1.21.1");
        let temp_head = dir.path().join("temp-snapshot/mc-1.21.1");

        fs::create_dir_all(base_proj.join("src/main/java")).unwrap();
        fs::create_dir_all(head_proj.join("src/main/java")).unwrap();
        fs::create_dir_all(temp_head.join("src/main/java")).unwrap();
        fs::write(
            checkout.join(PROJECTIONS_CATALOG),
            r#"{"schema_version":1,"projections":{"sfm-4.35.0/mc-1.21.1":{},"sfm-dev/mc-1.21.1":{}}}"#,
        )
        .unwrap();

        let lock = r#"{"schema_version":4,"target":"1.21.1"}"#;
        let base_body = "class Example {\n  void oldRun() {}\n}\n";
        let head_body = "class Example {\n  void run() { helper(); }\n}\n";
        fs::write(base_proj.join(LOCK_FILE), lock).unwrap();
        fs::write(base_proj.join("src/main/java/Example.java"), base_body).unwrap();
        fs::write(head_proj.join(LOCK_FILE), lock).unwrap();
        fs::write(head_proj.join("src/main/java/Example.java"), head_body).unwrap();
        // Temp snapshot copy without sfm-toolchain.lock.json!
        fs::write(temp_head.join("src/main/java/Example.java"), head_body).unwrap();

        let query = folder_query(
            &base_proj,
            &temp_head,
            DiffSide::Head,
            "src/main/java/Example.java",
            head_body,
        );
        let matcher = CallerMatcher::from_query(&query).unwrap();
        let resolved = query.resolve_projection(None, Some(&matcher)).unwrap();
        assert_eq!(resolved.canonical_root, head_proj.canonicalize().unwrap());

        // Also resolves when the temp snapshot copy DOES include the lock file.
        fs::write(temp_head.join(LOCK_FILE), lock).unwrap();
        let resolved_with_lock = query.resolve_projection(None, Some(&matcher)).unwrap();
        assert_eq!(
            resolved_with_lock.canonical_root,
            head_proj.canonicalize().unwrap()
        );
    }

    #[test]
    fn ambiguous_temp_snapshot_reports_matching_projections_without_guessing() {
        let dir = tempfile::tempdir().unwrap();
        let checkout = dir.path().join("sfm-checkout");
        let first_proj = checkout.join("platform/minecraft/projections/sfm-a/mc-1.21.1");
        let second_proj = checkout.join("platform/minecraft/projections/sfm-b/mc-1.21.1");
        let temp_head = dir.path().join("temp-snapshot/unrelated-dir");

        for root in [&first_proj, &second_proj, &temp_head] {
            fs::create_dir_all(root.join("src/main/java")).unwrap();
        }
        fs::write(
            checkout.join(PROJECTIONS_CATALOG),
            r#"{"schema_version":1,"projections":{"sfm-a/mc-1.21.1":{},"sfm-b/mc-1.21.1":{}}}"#,
        )
        .unwrap();

        let lock = r#"{"schema_version":4}"#;
        let body = "class Example {\n  void run() { helper(); }\n}\n";
        for root in [&first_proj, &second_proj] {
            fs::write(root.join(LOCK_FILE), lock).unwrap();
            fs::write(root.join("src/main/java/Example.java"), body).unwrap();
        }
        fs::write(temp_head.join("src/main/java/Example.java"), body).unwrap();

        let query = folder_query(
            &first_proj,
            &temp_head,
            DiffSide::Head,
            "src/main/java/Example.java",
            body,
        );
        let matcher = CallerMatcher::from_query(&query).unwrap();
        let error = format!(
            "{:#}",
            query.resolve_projection(None, Some(&matcher)).unwrap_err()
        );
        assert!(
            error.contains("matches multiple live SFM projections"),
            "{error}"
        );
        assert!(error.contains("sfm-a/mc-1.21.1"), "{error}");
        assert!(error.contains("sfm-b/mc-1.21.1"), "{error}");
        assert!(error.contains("TEAMY_GIT_SFM_HEAD_PROJECT"), "{error}");
    }

    #[test]
    fn explicit_override_works_even_when_temp_snapshot_was_deleted_or_lockless() {
        let dir = tempfile::tempdir().unwrap();
        let deleted_temp = dir.path().join("deleted-temp-snapshot");
        let real_proj = dir.path().join("real-projection");
        fs::create_dir_all(real_proj.join("src/main/java")).unwrap();
        fs::write(real_proj.join(LOCK_FILE), r#"{"schema_version":4}"#).unwrap();
        let body = "class Example {\n  void run() { helper(); }\n}\n";
        fs::write(real_proj.join("src/main/java/Example.java"), body).unwrap();

        let query = folder_query(
            &deleted_temp,
            &deleted_temp,
            DiffSide::Head,
            "src/main/java/Example.java",
            body,
        );
        let matcher = CallerMatcher::from_query(&query).unwrap();
        let resolved = query
            .resolve_projection(Some(&real_proj), Some(&matcher))
            .unwrap();
        assert_eq!(resolved.canonical_root, real_proj.canonicalize().unwrap());

        // When the reviewed folder DOES have a different lock, override rejects mismatch with both paths.
        fs::create_dir_all(&deleted_temp).unwrap();
        fs::write(deleted_temp.join(LOCK_FILE), r#"{"schema_version":3}"#).unwrap();
        let mismatch = format!(
            "{:#}",
            query
                .resolve_projection(Some(&real_proj), Some(&matcher))
                .unwrap_err()
        );
        assert!(
            mismatch.contains("SFM toolchain lock mismatch"),
            "{mismatch}"
        );
        assert!(
            mismatch.contains("TEAMY_GIT_SFM_HEAD_PROJECT"),
            "{mismatch}"
        );
    }

    #[test]
    fn subprocess_failure_captures_stderr_without_duplicated_exit_wording() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("standalone-temp-copy");
        fs::create_dir_all(proj.join("src/main/java")).unwrap();
        fs::write(proj.join(LOCK_FILE), r#"{"schema_version":4}"#).unwrap();
        let body = "class Example {\n  void run() { helper(); }\n}\n";
        fs::write(proj.join("src/main/java/Example.java"), body).unwrap();

        #[cfg(windows)]
        let script = "echo Error: 1>&2\r\necho    0: project has no containing checkout projections catalog 1>&2\r\necho Backtrace omitted. Run with RUST_BACKTRACE=1 1>&2\r\nexit /b 1";
        #[cfg(not(windows))]
        let script = "echo 'Error:' >&2\necho '   0: project has no containing checkout projections catalog' >&2\necho 'Backtrace omitted. Run with RUST_BACKTRACE=1' >&2\nexit 1";
        let fake_sfm = write_fake_sfm(dir.path(), "fake-sfm", script);

        let query = folder_query(
            &proj,
            &proj,
            DiffSide::Head,
            "src/main/java/Example.java",
            body,
        );
        let error = format!(
            "{:#}",
            query
                .resolve_with_overrides(None, Some(&fake_sfm))
                .unwrap_err()
        );
        assert!(error.contains("exit code 1"), "{error}");
        assert!(!error.contains("exit exit"), "{error}");
        assert!(
            error.contains("project has no containing checkout projections catalog"),
            "{error}"
        );
        assert!(error.contains("TEAMY_GIT_SFM_HEAD_PROJECT"), "{error}");
        assert!(!error.contains("Backtrace omitted."), "{error}");

        let rebuild_err = format!(
            "{:#}",
            query
                .rebuild_index_with_overrides(None, Some(&fake_sfm))
                .unwrap_err()
        );
        assert!(rebuild_err.contains("exit code 1"), "{rebuild_err}");
        assert!(!rebuild_err.contains("exit exit"), "{rebuild_err}");
        assert!(
            rebuild_err.contains("project has no containing checkout projections catalog"),
            "{rebuild_err}"
        );
    }

    #[test]
    fn ambiguous_definitions_keep_each_overload_and_open_only_the_selected_one() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("src/main/java");
        fs::create_dir_all(&base).unwrap();
        let body = "class Example {\n    void put(int n) {}\n    void put(String s) {}\n}\n";
        fs::write(base.join("Example.java"), body).unwrap();
        let candidate = |line, descriptor: &str| Definition {
            declaration_span: Span {
                report_path: Some("src/main/java/Example.java".into()),
                path: None,
                source_hash: format!("blake3:{}", blake3::hash(body.as_bytes())),
                start_line: line,
                end_line: line,
            },
            symbol: Some(Symbol {
                qualified_name: format!("Example.put{descriptor}"),
                name: Some("put".into()),
                descriptor: Some(descriptor.into()),
            }),
            confidence: Some("partially-resolved".into()),
        };
        let results = SfmCandidates {
            root: dir.path().canonicalize().unwrap(),
            definitions: vec![candidate(2, "(I)V"), candidate(3, "(Ljava/lang/String;)V")],
            name_only: false,
        };
        let rows = results.rows().collect::<Vec<_>>();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0, "Example.put(I)V");
        assert_eq!(rows[1].2, 3);
        assert!(rows.iter().all(|row| row.3));
        let preview = results.preview(1).unwrap();
        assert_eq!(preview.declaration_line, 3);
        assert!(preview.lines.iter().any(|line| !line.syntax.is_empty()));
        assert!(matches_source_hash(body.as_bytes(), &preview.source_hash));
        assert!(!matches_source_hash(b"changed", &preview.source_hash));
        assert!(
            results
                .preview(2)
                .unwrap_err()
                .to_string()
                .contains("Invalid declaration number")
        );
        fs::write(base.join("Example.java"), "class Example {}\n").unwrap();
        assert!(
            results
                .preview(0)
                .unwrap_err()
                .to_string()
                .contains("changed after SFM resolved it")
        );
    }

    #[test]
    fn accepts_both_sfm_span_report_shapes() {
        let position = r#"{"schema":"sfm.definition-at-position-result/3","outcome":"resolved","definitions":[{"declaration_span":{"report_path":"src/main/java/A.java","source_hash":"blake3:abc","start_line":2,"end_line":4},"confidence":"exact"}],"context":{"ignored":true}}"#;
        let reply = facet_json::from_str::<Reply>(position).unwrap();
        assert_eq!(
            reply.definitions[0].declaration_span.report_path.as_deref(),
            Some("src/main/java/A.java")
        );
        let list = r#"{"schema":"sfm.symbol-list/1","outcome":"found","definitions":[{"declaration_span":{"path":"src/main/java/A.java","source_hash":"blake3:abc","start_line":2,"end_line":4}}]}"#;
        assert_eq!(
            facet_json::from_str::<Reply>(list).unwrap().definitions[0]
                .declaration_span
                .path
                .as_deref(),
            Some("src/main/java/A.java")
        );
    }
}
