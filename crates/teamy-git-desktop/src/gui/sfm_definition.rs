use crate::document::SourceDiff;
use crate::domain::BlobId;
use crate::domain::DiffLine;
use crate::domain::DiffSide;
use crate::domain::LineEnding;
use crate::domain::RepoRelativePath;
use crate::domain::ReviewSource;
use crate::git_review::GitReviewReader;
use eyre::Context;
use eyre::Result;
use eyre::bail;
use eyre::ensure;
use facet::Facet;
use std::env;
use std::fs::File;
use std::fs::{self};
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

const MAX_FILE: u64 = 2 * 1024 * 1024;
const MAX_REPLY: u64 = 8 * 1024 * 1024;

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

#[derive(Debug)]
pub(super) struct SfmCandidates {
    root: PathBuf,
    definitions: Vec<Definition>,
    name_only: bool,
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
    fn projection(&self) -> Result<(PathBuf, PathBuf, Vec<u8>)> {
        let pair = self
            .source
            .folders
            .as_ref()
            .ok_or_else(|| eyre::eyre!("Open an SFM folder review first"))?;
        let folder = match self.side {
            DiffSide::Base if pair.base_git.is_some() => {
                bail!("The base is a Git revision, not a live projection");
            }
            DiffSide::Base => &pair.base,
            DiffSide::Head => &pair.head,
        };
        let reviewed_root = Path::new(folder);
        ensure!(
            reviewed_root.is_absolute(),
            "The projection root must be absolute"
        );
        let reviewed_root = reviewed_root
            .canonicalize()
            .wrap_err("Review source folder is unavailable")?;
        let reviewed_lock = read_small(&contained(&reviewed_root, "sfm-toolchain.lock.json")?)?;
        // Explicit launch-scoped overrides are useful for reviews made from
        // tracked exports. Never infer another checkout from a folder name.
        let option = match self.side {
            DiffSide::Base => "TEAMY_GIT_SFM_BASE_PROJECT",
            DiffSide::Head => "TEAMY_GIT_SFM_HEAD_PROJECT",
        };
        let override_root = env::var_os(option).map(PathBuf::from);
        let root = override_root.as_deref().unwrap_or(&reviewed_root);
        ensure!(
            root.is_absolute(),
            "The live SFM projection override must be absolute"
        );
        let canonical_root = root
            .canonicalize()
            .wrap_err("Live SFM projection is unavailable")?;
        let lock = contained(&canonical_root, "sfm-toolchain.lock.json")?;
        ensure!(
            lock.is_file(),
            "Select the complete SFM projection folder containing sfm-toolchain.lock.json"
        );
        let lock_before = read_small(&lock)?;
        ensure!(
            lock_before == reviewed_lock,
            "Live SFM toolchain lock differs from the reviewed projection"
        );
        Ok((root.to_path_buf(), canonical_root, lock_before))
    }

    pub(super) fn rebuild_index(&self) -> Result<()> {
        let (root, canonical, lock) = self.projection()?;
        let bin = sfm_binary(&canonical)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (status, bytes) = runtime.block_on(async {
            tokio::time::timeout(
                Duration::from_secs(300),
                run_sfm_report(&bin, &root, &["index", "refresh"], &[]),
            )
            .await
            .wrap_err("SFM index rebuild timed out")?
        })?;
        ensure!(
            status.success(),
            "SFM index rebuild failed ({status}). Check the SFM run log for details."
        );
        ensure!(!bytes.is_empty(), "SFM index rebuild returned no report");
        ensure!(
            read_small(&contained(&canonical, "sfm-toolchain.lock.json")?)? == lock,
            "The projection lock changed during the rebuild; reopen the review"
        );
        Ok(())
    }

    pub(super) fn resolve(&self) -> Result<SfmCandidates> {
        let (root, canonical_root, lock_before) = self.projection()?;
        let caller = contained(&canonical_root, self.file.as_str())?;
        let lock = contained(&canonical_root, "sfm-toolchain.lock.json")?;
        let caller_before = read_small(&caller)?;
        match &self.version {
            CallerVersion::Pinned(blob) => ensure!(
                caller_before
                    == GitReviewReader::open_source(&self.source)?.read_blob_bytes(blob)?,
                "Live caller differs from the reviewed bytes; refresh the comparison before looking up this position"
            ),
            CallerVersion::Live(hash) => ensure!(
                matches_source_hash(&caller_before, hash),
                "Live source changed since this tab was opened; reopen its definition"
            ),
        }
        let (root_id, relative) = source_relative(self.file.as_str()).ok_or_else(|| {
            eyre::eyre!("This file is outside the supported SFM Java source sets")
        })?;
        let bin = sfm_binary(&canonical_root)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let result = runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(15), async {
                let line = self.line.to_string();
                let column = self.column.to_string();
                let position = run_sfm(
                    &bin,
                    &root,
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
                    "This SFM version uses an unsupported definition response"
                );
                if !position.definitions.is_empty() {
                    return Ok((position.definitions, false));
                }
                ensure!(
                    matches!(
                        position.outcome.as_str(),
                        "no-symbol" | "unresolved" | "ambiguous"
                    ),
                    "SFM did not return a navigable definition ({})",
                    position.outcome
                );
                // A declaration search is deliberately not a typed jump. Never
                // choose a declaration if the name is repeated or overloaded.
                let mut definitions = Vec::new();
                for pattern in declaration_patterns(&self.symbol) {
                    let matches = run_sfm(&bin, &root, "list", &[&pattern]).await?;
                    ensure!(
                        matches.schema == "sfm.symbol-list/1",
                        "Unexpected SFM declaration response"
                    );
                    definitions.extend(matches.definitions.into_iter().filter(|definition| {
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
            .wrap_err("SFM definition lookup timed out")?
        })?;
        ensure!(
            read_small(&caller)? == caller_before && read_small(&lock)? == lock_before,
            "The projection changed during lookup; try a fresh comparison"
        );
        let (definitions, name_only) = result;
        ensure!(
            !definitions.is_empty(),
            "SFM found no matching declarations"
        );
        Ok(SfmCandidates {
            root: canonical_root,
            definitions,
            name_only,
        })
    }
}

fn declaration_patterns(symbol: &str) -> [String; 2] {
    // SFM's canonical selector appends the JVM descriptor to a method name;
    // an exact suffix is sufficient only for types, fields and untyped members.
    [format!("* {symbol}(*)*"), format!("*{symbol}")]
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
            && relative.ends_with(".java")
        {
            return Some((root, relative));
        }
    }
    None
}

fn contained(root: &Path, path: &str) -> Result<PathBuf> {
    let relative = RepoRelativePath::parse(path)?;
    let target = root
        .join(relative.as_str())
        .canonicalize()
        .wrap_err_with(|| format!("{relative} is unavailable"))?;
    ensure!(
        target.starts_with(root) && target.is_file(),
        "Source is not a file inside the selected SFM projection"
    );
    Ok(target)
}

fn read_small(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        u64::try_from(bytes.len())? <= MAX_FILE,
        "Source exceeds the preview size limit"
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
        .ok_or_else(|| eyre::eyre!("SFM did not identify a local source path"))?;
    ensure!(
        source_relative(path).is_some(),
        "The definition is outside the selected projection; dependency source previews are not supported yet"
    );
    let bytes = read_small(&contained(root, path)?)?;
    ensure!(
        matches_source_hash(&bytes, &span.source_hash),
        "The definition changed after SFM resolved it"
    );
    let source = String::from_utf8(bytes)?;
    let first_line = span.start_line.saturating_sub(3).max(1);
    ensure!(
        span.start_line != 0 && span.end_line >= span.start_line,
        "Invalid SFM source span"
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
            let mut spans = syntax
                .get_mut(index)
                .map(std::mem::take)
                .unwrap_or_default();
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
        "SFM returned a location beyond the source"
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
        .ok_or_else(|| eyre::eyre!("Install the SFM CLI on PATH to resolve this definition"))
}

async fn run_sfm(bin: &Path, root: &Path, verb: &str, args: &[&str]) -> Result<Reply> {
    let (status, bytes) = run_sfm_report(bin, root, &[verb], args).await?;
    ensure!(
        !bytes.is_empty(),
        "SFM returned no symbol report (exit {status})"
    );
    let text = String::from_utf8(bytes)?;
    facet_json::from_str(&text).wrap_err("SFM returned an incompatible symbol report")
}

async fn run_sfm_report(
    bin: &Path,
    root: &Path,
    verbs: &[&str],
    args: &[&str],
) -> Result<(std::process::ExitStatus, Vec<u8>)> {
    let mut command = Command::new(bin);
    command
        .args(["--output-format", "json", "--log-filter", "error", "symbol"])
        .args(verbs)
        .arg("--project-root")
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command.spawn().wrap_err("Could not start the SFM CLI")?;
    let pipe = child
        .stdout
        .take()
        .ok_or_else(|| eyre::eyre!("SFM stdout is unavailable"))?;
    let mut bytes = Vec::new();
    pipe.take(MAX_REPLY + 1).read_to_end(&mut bytes).await?;
    ensure!(
        u64::try_from(bytes.len())? <= MAX_REPLY,
        "SFM reply exceeds its size limit"
    );
    let status = child.wait().await?;
    Ok((status, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(results.preview(2).is_err());
        fs::write(base.join("Example.java"), "class Example {}\n").unwrap();
        assert!(results.preview(0).is_err());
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
