use crate::layout::Layout;
use crate::layout::Record;
use eyre::Result;
use eyre::WrapErr;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use sha2::Digest;
use sha2::Sha256;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::Cursor;
use std::io::Read;
use std::path::Path;
use teamy_cancellation::CancellationScope;
use zip::ZipArchive;

pub const MAX_JAR_BYTES: usize = 128 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct ArchiveInfo {
    pub sha256: String,
    pub bytes: usize,
    pub entries: usize,
    pub directories: usize,
    pub expanded_bytes: usize,
}

#[derive(Debug)]
pub(super) struct Archive<'a> {
    pub info: ArchiveInfo,
    pub entries: BTreeMap<String, Record>,
    pub bytes: &'a [u8],
    zip: ZipArchive<Cursor<&'a [u8]>>,
}

pub(crate) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Compute the archive identity without parsing or inflating its payloads.
/// # Errors
/// Returns an error on cancellation.
pub fn hash_archive(bytes: &[u8], cancel: &CancellationScope) -> Result<String> {
    let mut hash = Sha256::new();
    for chunk in bytes.chunks(256 * 1024) {
        cancel.bail_if_cancelled()?;
        hash.update(chunk);
    }
    Ok(format!("{:x}", hash.finalize()))
}

/// Read one bounded regular file. The inventory and all subsequent payload
/// reads use these same bytes, even if the original path later changes.
///
/// # Errors
/// Rejects non-files, oversized inputs, cancellation and I/O failures.
pub fn read_jar(path: &Path, cancel: &CancellationScope) -> Result<Vec<u8>> {
    cancel.bail_if_cancelled()?;
    let file = File::open(path).wrap_err_with(|| format!("Cannot open JAR {}", path.display()))?;
    let info = file.metadata()?;
    ensure!(
        info.is_file(),
        "Expected a regular JAR at {}",
        path.display()
    );
    let size = usize::try_from(info.len())?;
    ensure!(size <= MAX_JAR_BYTES, "JAR exceeds 128 MiB");
    read_exact_size(file, size, cancel).wrap_err_with(|| format!("Reading {}", path.display()))
}

fn read_exact_size(
    mut input: impl Read,
    expected: usize,
    cancel: &CancellationScope,
) -> Result<Vec<u8>> {
    let mut data = Vec::with_capacity(expected);
    let mut buf = [0; 16 * 1024];
    loop {
        cancel.bail_if_cancelled()?;
        let read = input.read(&mut buf)?;
        if read == 0 {
            break;
        }
        ensure!(
            data.len() + read <= expected,
            "Input exceeds the declared size"
        );
        data.extend_from_slice(&buf[..read]);
    }
    ensure!(
        data.len() == expected,
        "Incomplete input (expected {expected} bytes)"
    );
    Ok(data)
}

impl<'a> Archive<'a> {
    pub fn parse(bytes: &'a [u8], cancel: &CancellationScope) -> Result<Self> {
        cancel.bail_if_cancelled()?;
        ensure!(bytes.len() <= MAX_JAR_BYTES, "JAR exceeds 128 MiB");
        let layout = Layout::parse(bytes, cancel)?;
        let mut zip = ZipArchive::new(Cursor::new(bytes))?;
        ensure!(
            zip.len() == layout.records.len(),
            "Duplicate ZIP entry names"
        );
        ensure!(
            zip.offset() == 0 && usize::try_from(zip.central_directory_start())? == layout.central,
            "ZIP directory layout is ambiguous"
        );
        let mut entries = BTreeMap::new();
        let mut dirs = BTreeSet::new();
        for record in layout.records {
            cancel.bail_if_cancelled()?;
            let file = zip.by_index_raw(record.index)?;
            ensure!(
                file.name_raw() == record.name.as_bytes()
                    && !file.is_symlink()
                    && file.is_dir() == record.directory
                    && !file.encrypted()
                    && file.unix_mode().is_none_or(|mode| match mode & 0o170_000 {
                        0 => true,
                        0o100_000 => !record.directory,
                        0o040_000 => record.directory,
                        _ => false,
                    })
                    && usize::try_from(file.header_start())? == record.local
                    && file.data_start() == Some(u64::try_from(record.data.start)?)
                    && usize::try_from(file.compressed_size())? == record.data.len()
                    && usize::try_from(file.size())? == record.expanded
                    && file.crc32() == record.crc,
                "Unsupported or inconsistent ZIP entry {:?}",
                record.name
            );
            if record.directory {
                dirs.insert(record.name.trim_end_matches('/').to_owned());
            }
            let name = record.name.clone();
            ensure!(
                entries.insert(name, record).is_none(),
                "Duplicate ZIP entries"
            );
        }
        for name in entries.keys() {
            ensure!(
                !dirs.contains(name),
                "File and directory share the same path {name:?}"
            );
            for (i, _) in name.match_indices('/') {
                ensure!(
                    !entries.contains_key(&name[..i]),
                    "File blocks ZIP path {name:?}"
                );
            }
        }
        let info = ArchiveInfo {
            sha256: hash_archive(bytes, cancel)?,
            bytes: bytes.len(),
            entries: entries.len() - dirs.len(),
            directories: dirs.len(),
            expanded_bytes: layout.expanded,
        };
        Ok(Self {
            info,
            entries,
            bytes,
            zip,
        })
    }

    pub fn comment(&self) -> &[u8] {
        self.zip.comment()
    }

    pub fn payload(&mut self, path: &str, cancel: &CancellationScope) -> Result<Option<Vec<u8>>> {
        let Some(record) = self.entries.get(path) else {
            return Ok(None);
        };
        let mut file = self.zip.by_index(record.index)?;
        // Read through EOF so the decoder also checks the entry CRC.
        let bytes = read_exact_size(&mut file, record.expanded, cancel)
            .wrap_err_with(|| format!("Invalid payload for {path:?}"))?;
        Ok(Some(bytes))
    }
}

pub(super) fn metadata_path(keys: &BTreeSet<String>) -> Result<String> {
    for suffix in 0..=keys.len() {
        let prefix = if suffix == 0 {
            "@archive".to_owned()
        } else {
            format!("@archive-{suffix}")
        };
        let sub = format!("{prefix}/");
        if !keys.contains(&prefix)
            && !keys
                .range(sub.clone()..)
                .next()
                .is_some_and(|name| name.starts_with(&sub))
        {
            return Ok(format!("{sub}ZIP metadata.txt"));
        }
    }
    Err(eyre!("Cannot reserve an unambiguous ZIP metadata path"))
}
