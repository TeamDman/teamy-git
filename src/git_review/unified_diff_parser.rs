use super::FileHunkSummary;
use super::GitReviewError as Error;
use crate::domain::BaseDeletionIndicator;
use crate::domain::BlobId;
use crate::domain::ChangedFile;
use crate::domain::FileChangeKind;
use crate::domain::GitFileMode;
use crate::domain::LineRange;
use crate::domain::RepoRelativePath;
use std::collections::BTreeMap;

#[derive(Debug)]
pub(super) struct UnifiedDiffParser;

impl UnifiedDiffParser {
    fn oid(s: &str) -> Result<Option<BlobId>, Error> {
        let id = BlobId::parse(s).map_err(|e| Error::invalid(e.to_string()))?;
        Ok((!s.bytes().all(|b| b == b'0')).then_some(id))
    }

    /// # Errors
    /// Rejects truncated records, unsupported statuses and invalid IDs or paths.
    pub fn parse_diff_tree_raw(bytes: &[u8]) -> Result<Vec<ChangedFile>, Error> {
        if !bytes.is_empty() && !bytes.ends_with(&[0]) {
            return Err(Error::invalid("unterminated raw record"));
        }
        let mut records = str::from_utf8(bytes)
            .map_err(|e| Error::invalid(e.to_string()))?
            .split_terminator('\0');
        let mut files = Vec::new();
        while let Some(header) = records.next() {
            let mut fields = header.split_ascii_whitespace();
            let (Some(old_mode), Some(new_mode), Some(base), Some(head), Some(status), None) = (
                fields.next(),
                fields.next(),
                fields.next(),
                fields.next(),
                fields.next(),
                fields.next(),
            ) else {
                return Err(Error::invalid("invalid raw record"));
            };
            if !old_mode.starts_with(':') {
                return Err(Error::invalid("missing raw record prefix"));
            }
            let base_mode = GitFileMode::parse_raw(&old_mode[1..])
                .map_err(|e| Error::invalid(e.to_string()))?;
            let head_mode =
                GitFileMode::parse_raw(new_mode).map_err(|e| Error::invalid(e.to_string()))?;
            let mut path = || {
                RepoRelativePath::parse(records.next().unwrap_or_default())
                    .map_err(|e| Error::invalid(e.to_string()))
            };
            let first = path()?;
            let (change_kind, old_path, path) = match status.as_bytes()[0] {
                b'A' => (FileChangeKind::Added, None, first),
                b'M' | b'T' => (FileChangeKind::Modified, None, first),
                b'D' => (FileChangeKind::Deleted, None, first),
                b'R' => (FileChangeKind::Renamed, Some(first), path()?),
                b'C' => (FileChangeKind::Added, Some(first), path()?),
                _ => return Err(Error::invalid("unknown diff status")),
            };
            files.push(ChangedFile {
                path,
                old_path,
                change_kind,
                base_mode,
                head_mode,
                base_blob_id: Self::oid(base)?,
                head_blob_id: Self::oid(head)?,
                added_lines: vec![],
                deletions: vec![],
            });
        }
        Ok(files)
    }

    fn coordinates(s: &str) -> Result<(usize, usize), Error> {
        let (start, count) = s.split_once(',').unwrap_or((s, "1"));
        Ok((
            start
                .parse::<usize>()
                .map_err(|e| Error::invalid(e.to_string()))?,
            count
                .parse::<usize>()
                .map_err(|e| Error::invalid(e.to_string()))?,
        ))
    }

    fn lines(start: usize, count: usize) -> Result<LineRange, Error> {
        let end = start
            .checked_add(count - 1)
            .ok_or_else(|| Error::invalid("line overflow"))?;
        LineRange::new(start, end).map_err(|e| Error::invalid(e.to_string()))
    }

    fn hunk(header: &str, summary: &mut FileHunkSummary) -> Result<(usize, usize), Error> {
        let Some((old, new)) = header.trim_end().split_once(" +") else {
            return Err(Error::invalid("invalid hunk header"));
        };
        let (base, removed) = Self::coordinates(old)?;
        let (head, added) = Self::coordinates(new)?;
        if added > 0 {
            summary.added_lines.push(Self::lines(head, added)?);
        }
        if removed > 0 {
            summary.deletions.push(BaseDeletionIndicator {
                head_anchor_line: if added == 0 {
                    head
                } else {
                    head.saturating_sub(1)
                },
                base_lines: Self::lines(base, removed)?,
                deleted_line_count: removed,
            });
        }
        Ok((removed, added))
    }

    fn path(raw: &str) -> Result<RepoRelativePath, Error> {
        let Some(quoted) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
            return RepoRelativePath::parse(raw).map_err(|e| Error::invalid(e.to_string()));
        };
        let mut bytes = quoted.bytes();
        let mut decoded = Vec::new();
        while let Some(b) = bytes.next() {
            if b != b'\\' {
                decoded.push(b);
                continue;
            }
            decoded.push(match bytes.next() {
                Some(b'"') => b'"',
                Some(b't') => b'\t',
                Some(b'a') => 7,
                Some(b'b') => 8,
                Some(b'f') => 12,
                Some(b'v') => 11,
                Some(first @ b'0'..=b'3') => {
                    let mut value = first - b'0';
                    for _ in 0..2 {
                        let Some(digit @ b'0'..=b'7') = bytes.next() else {
                            return Err(Error::invalid("invalid octal path escape"));
                        };
                        value = value * 8 + (digit - b'0');
                    }
                    value
                }
                _ => return Err(Error::invalid("unsupported path escape")),
            });
        }
        RepoRelativePath::parse(
            String::from_utf8(decoded).map_err(|e| Error::invalid(e.to_string()))?,
        )
        .map_err(|e| Error::invalid(e.to_string()))
    }

    fn header_path(header: &str) -> Result<RepoRelativePath, Error> {
        // Unquoted paths can themselves contain " b/". For same-path diffs both names must agree.
        if let Some(pair) = header.strip_prefix("a/") {
            for (i, _) in pair.match_indices(" b/") {
                if pair[..i] == pair[i + 3..] {
                    return Self::path(&pair[..i]);
                }
            }
            if let Some((_, name)) = pair.split_once(" b/") {
                return Self::path(name);
            }
        }
        if let Some((_, name)) = header.split_once("\" b/") {
            return Self::path(name);
        }
        let (_, name) = header
            .rsplit_once(" \"b/")
            .ok_or_else(|| Error::invalid("invalid diff paths"))?;
        Self::path(&format!("\"{name}"))
    }

    /// # Errors
    /// Rejects malformed file and hunk headers. Body lines are opaque bytes.
    pub fn parse_unified_zero_patch(
        bytes: &[u8],
    ) -> Result<BTreeMap<RepoRelativePath, FileHunkSummary>, Error> {
        let mut result = BTreeMap::new();
        let mut path = None;
        let mut summary = FileHunkSummary::default();
        let mut remaining = (0, 0);
        for line in bytes.split(|&b| b == b'\n') {
            // A line added by a hunk can look exactly like a +++ header.
            match line.first() {
                Some(b'+') if remaining.1 > 0 => {
                    remaining.1 -= 1;
                    continue;
                }
                Some(b'-') if remaining.0 > 0 => {
                    remaining.0 -= 1;
                    continue;
                }
                Some(b' ') if remaining.0 > 0 && remaining.1 > 0 => {
                    remaining.0 -= 1;
                    remaining.1 -= 1;
                    continue;
                }
                _ => {}
            }
            let header_line = line.strip_suffix(b"\r").unwrap_or(line);
            if let Some(raw) = header_line.strip_prefix(b"diff --git ") {
                if let Some(prev) = path.take() {
                    result.insert(prev, summary);
                    summary = FileHunkSummary::default();
                }
                path = Some(Self::header_path(
                    str::from_utf8(raw).map_err(|e| Error::invalid(e.to_string()))?,
                )?);
                remaining = (0, 0);
            } else if let Some(raw) = header_line
                .strip_prefix(b"rename to ")
                .or_else(|| header_line.strip_prefix(b"copy to "))
            {
                path = Some(Self::path(
                    str::from_utf8(raw).map_err(|e| Error::invalid(e.to_string()))?,
                )?);
            } else if let Some(raw) = header_line.strip_prefix(b"+++ ") {
                let raw = str::from_utf8(raw)
                    .map_err(|e| Error::invalid(e.to_string()))?
                    .trim_end_matches('\t');
                if let Some(name) = raw.strip_prefix("b/") {
                    path = Some(Self::path(name)?);
                } else if let Some(name) = raw.strip_prefix("\"b/") {
                    path = Some(Self::path(&format!("\"{name}"))?);
                }
            } else if let Some(raw) = header_line.strip_prefix(b"@@ -") {
                if path.is_none() {
                    return Err(Error::invalid("hunk without file"));
                }
                let closing = raw
                    .windows(3)
                    .position(|bytes| bytes == b" @@")
                    .ok_or_else(|| Error::invalid("unterminated hunk header"))?;
                remaining = Self::hunk(
                    str::from_utf8(&raw[..closing]).map_err(|e| Error::invalid(e.to_string()))?,
                    &mut summary,
                )?;
            }
        }
        if let Some(last) = path {
            result.insert(last, summary);
        }
        Ok(result)
    }
}

#[test]
fn quoted_paths_and_non_utf8_hunk_content() {
    let patch=b"diff --git \"a/caf\\303\\251\" \"b/caf\\303\\251\"\n+++ \"b/caf\\303\\251\"\n@@ -10,3 +10,5 @@ \xff\n-\xff\n-\xfe\n-x\n+++ b/fake\n+y\n+y\n+y\n+y\n@@ -17 +18,0 @@\n-a\n";
    let files = UnifiedDiffParser::parse_unified_zero_patch(patch).unwrap();
    let summary = &files[&RepoRelativePath::parse("café").unwrap()];
    assert_eq!(summary.added_lines, [LineRange::new(10, 14).unwrap()]);
    assert_eq!(
        summary.deletions[0].base_lines,
        LineRange::new(10, 12).unwrap()
    );
    assert_eq!(summary.deletions[0].head_anchor_line, 9);
    assert_eq!(summary.deletions[1].head_anchor_line, 18);
}

#[test]
fn copy_keeps_both_paths() {
    let record = format!(
        ":100644 100644 {} {} C100\0original\0copy\0",
        "1".repeat(64),
        "2".repeat(64)
    );
    let files = UnifiedDiffParser::parse_diff_tree_raw(record.as_bytes()).unwrap();
    assert_eq!(files[0].path.as_str(), "copy");
    assert_eq!(files[0].old_path.as_ref().unwrap().as_str(), "original");
    assert_eq!(files[0].head_mode, Some(GitFileMode::Regular));
}

#[test]
fn parses_submodule_mode_and_crlf_headers() {
    let record = format!(
        ":160000 160000 {} {} M\0vendor/sub\0",
        "1".repeat(40),
        "2".repeat(40)
    );
    let files = UnifiedDiffParser::parse_diff_tree_raw(record.as_bytes()).unwrap();
    assert_eq!(files[0].head_mode, Some(GitFileMode::Submodule));

    let patch = b"diff --git a/doc.md b/doc.md\r\n+++ b/doc.md\r\n@@ -1,0 +1,2 @@\r\n+a\r\n+b\r\n";
    let parsed = UnifiedDiffParser::parse_unified_zero_patch(patch).unwrap();
    let summary = &parsed[&RepoRelativePath::parse("doc.md").unwrap()];
    assert_eq!(summary.added_lines, [LineRange::new(1, 2).unwrap()]);
}
