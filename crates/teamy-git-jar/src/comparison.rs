use crate::ArchiveInfo;
use crate::archive::Archive;
use crate::archive::digest;
use crate::archive::metadata_path;
use crate::layout::Record;
use eyre::Result;
use eyre::WrapErr;
use facet::Facet;
use sha2::Digest;
use sha2::Sha256;
use std::collections::BTreeSet;
use std::fmt::Write;
use teamy_cancellation::CancellationScope;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct JarInventory {
    pub base: ArchiveInfo,
    pub head: ArchiveInfo,
    pub unchanged: usize,
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
    /// A synthetic text document describing ZIP changes outside the
    /// uncompressed payloads. Never replaces an actual entry.
    pub metadata_path: Option<String>,
}

impl JarInventory {
    #[must_use]
    pub const fn changed_payloads(&self) -> usize {
        self.added + self.removed + self.modified
    }
}

/// Uncompressed, byte-exact sides of one change, or the generated ZIP report.
/// The caller consumes one pair at a time, keeping memory bounded.
#[derive(Debug)]
pub struct EntryChange<'a> {
    pub path: &'a str,
    pub base: Option<&'a [u8]>,
    pub head: Option<&'a [u8]>,
    pub metadata: bool,
}

/// Visit changed file payloads in path order, followed by at most one
/// archive metadata document. A caller must stage results until success.
///
/// # Errors
/// Fails on invalid, ambiguous or over-budget archives, cancellation,
/// a decompression or CRC error, or a visitor error.
pub fn compare_jars(
    base: &[u8],
    head: &[u8],
    cancel: &CancellationScope,
    mut visit: impl FnMut(EntryChange<'_>) -> Result<()>,
) -> Result<JarInventory> {
    let mut left = Archive::parse(base, cancel).wrap_err("Invalid base JAR")?;
    let mut right = Archive::parse(head, cancel).wrap_err("Invalid head JAR")?;
    let paths: BTreeSet<_> = left
        .entries
        .keys()
        .chain(right.entries.keys())
        .cloned()
        .collect();
    let mut meta = Metadata::new(&left, &right)?;
    let mut result = JarInventory {
        base: left.info.clone(),
        head: right.info.clone(),
        unchanged: 0,
        added: 0,
        removed: 0,
        modified: 0,
        metadata_path: None,
    };
    for path in &paths {
        cancel.bail_if_cancelled()?;
        let before = left.payload(path, cancel).wrap_err("Reading base JAR")?;
        let after = right.payload(path, cancel).wrap_err("Reading head JAR")?;
        let same = before == after;
        meta.observe(&left, &right, path, same)?;
        if path.ends_with('/') {
            continue;
        }
        match (before.is_some(), after.is_some()) {
            (false, true) => result.added += 1,
            (true, false) => result.removed += 1,
            _ if same => {
                result.unchanged += 1;
                continue;
            }
            _ => result.modified += 1,
        }
        visit(EntryChange {
            path,
            base: before.as_deref(),
            head: after.as_deref(),
            metadata: false,
        })?;
    }
    if meta.base != meta.head || (base != head && result.changed_payloads() == 0) {
        let path = metadata_path(&paths)?;
        let render = |archive: &Archive, rows: &str| {
            format!(
                "ZIP packaging · raw archive SHA-256 {}\n{rows}",
                archive.info.sha256
            )
        };
        let a = render(&left, &meta.base);
        let b = render(&right, &meta.head);
        visit(EntryChange {
            path: &path,
            base: Some(a.as_bytes()),
            head: Some(b.as_bytes()),
            metadata: true,
        })?;
        result.metadata_path = Some(path);
    }
    cancel.bail_if_cancelled()?;
    Ok(result)
}

#[derive(Debug, Default)]
struct Metadata {
    base: String,
    head: String,
}

impl Metadata {
    fn new(left: &Archive, right: &Archive) -> Result<Self> {
        let mut report = Self::default();
        if left.comment() != right.comment() {
            for (rows, archive) in [(&mut report.base, left), (&mut report.head, right)] {
                writeln!(
                    rows,
                    "Archive comment · {} bytes · SHA-256 {}",
                    archive.comment().len(),
                    digest(archive.comment())
                )?;
            }
        }
        report.orders(left, right, true)?;
        report.orders(left, right, false)?;
        Ok(report)
    }

    // Compare the relative order of shared entries. A new entry at the
    // start should not flag every following entry as a metadata change.
    fn orders(&mut self, left: &Archive, right: &Archive, local: bool) -> Result<()> {
        fn order<'a>(archive: &'a Archive, other: &Archive, local: bool) -> Vec<&'a str> {
            let mut records: Vec<_> = archive
                .entries
                .values()
                .filter(|r| other.entries.contains_key(&r.name))
                .collect();
            records.sort_unstable_by_key(|r| if local { r.order } else { r.index });
            records
                .into_iter()
                .map(|record| record.name.as_str())
                .collect()
        }
        fn order_hash(records: &[&str]) -> String {
            let mut hash = Sha256::new();
            for path in records {
                hash.update(path.as_bytes());
                hash.update([0]);
            }
            format!("{:x}", hash.finalize())
        }
        let a = order(left, right, local);
        let b = order(right, left, local);
        if a != b {
            let a = order_hash(&a);
            let b = order_hash(&b);
            let kind = if local { "Local" } else { "Directory" };
            writeln!(self.base, "{kind} order · SHA-256 {a}")?;
            writeln!(self.head, "{kind} order · SHA-256 {b}")?;
        }
        Ok(())
    }

    fn observe(&mut self, left: &Archive, right: &Archive, path: &str, same: bool) -> Result<()> {
        match (left.entries.get(path), right.entries.get(path)) {
            (Some(a), Some(b)) => {
                if a.header != b.header {
                    Self::write(&mut self.base, a)?;
                    Self::write(&mut self.head, b)?;
                }
                let x = &left.bytes[a.data.clone()];
                let y = &right.bytes[b.data.clone()];
                if same && x != y {
                    writeln!(self.base, "{path} · packed SHA-256 {}", digest(x))?;
                    writeln!(self.head, "{path} · packed SHA-256 {}", digest(y))?;
                }
            }
            (Some(dir), None) if dir.directory => Self::write(&mut self.base, dir)?,
            (None, Some(dir)) if dir.directory => Self::write(&mut self.head, dir)?,
            _ => {}
        }
        Ok(())
    }

    fn write(out: &mut String, entry: &Record) -> Result<()> {
        let method = if entry.method == 0 {
            "stored"
        } else {
            "deflate"
        };
        let date = entry.date;
        let time = entry.time;
        writeln!(
            out,
            "{} · {method} · {:04}-{:02}-{:02} {:02}:{:02}:{:02} · attrs {:08x} · headers {}",
            entry.name,
            1980 + (date >> 9),
            (date >> 5) & 15,
            date & 31,
            time >> 11,
            (time >> 5) & 63,
            2 * (time & 31),
            entry.mode,
            entry.header
        )?;
        Ok(())
    }
}
