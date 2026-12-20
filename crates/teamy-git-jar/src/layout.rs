//! Validate the physical ZIP32 structure before interpreting entry payloads.
//! zip-rs indexes names in a map. A duplicate would otherwise hide a record.
use eyre::Result;
use eyre::ensure;
use eyre::eyre;
use sha2::Digest;
use sha2::Sha256;
use std::ops::Range;
use std::str;
use teamy_cancellation::CancellationScope;

const MAX_ENTRIES: usize = 20_000;
const MAX_CENTRAL: usize = 16 * 1024 * 1024;
pub const MAX_ENTRY: usize = 32 * 1024 * 1024;
const MAX_EXPANDED: usize = 512 * 1024 * 1024;
const MAX_NAME: usize = 1024;
const MAX_DEPTH: usize = 64;

#[derive(Debug)]
pub(super) struct Layout {
    pub central: usize,
    pub records: Vec<Record>,
    pub expanded: usize,
}

#[derive(Debug)]
pub(super) struct Record {
    pub name: String,
    pub directory: bool,
    pub local: usize,
    pub data: Range<usize>,
    pub expanded: usize,
    pub crc: u32,
    pub method: u16,
    pub date: u16,
    pub time: u16,
    pub mode: u32,
    pub header: String,
    pub index: usize,
    pub order: usize,
}

fn take(data: &[u8], start: usize, len: usize) -> Result<&[u8]> {
    data.get(start..)
        .and_then(|p| p.get(..len))
        .ok_or_else(|| eyre!("Truncated ZIP record"))
}

fn word(data: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(take(data, at, 2)?.try_into()?))
}

fn dword(data: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(take(data, at, 4)?.try_into()?))
}

fn path(raw: &[u8]) -> Result<&str> {
    let name = str::from_utf8(raw)?;
    let key = name.strip_suffix('/').unwrap_or(name);
    ensure!(
        name.len() <= MAX_NAME
            && !key.contains(['\\', ':'])
            && !key.chars().any(char::is_control)
            && key.split('/').count() <= MAX_DEPTH
            && !key
                .split('/')
                .any(|part| matches!(part, "" | "." | "..") || part.eq_ignore_ascii_case(".git")),
        "Unsupported archive path {name:?}"
    );
    Ok(name)
}

impl Layout {
    pub fn parse(bytes: &[u8], cancel: &CancellationScope) -> Result<Self> {
        // Restrict to single-volume, ordinary ZIPs. Reject ambiguous endings
        // before the library can allocate from an alternate ZIP64 directory.
        let offset = bytes.len().saturating_sub(22 + usize::from(u16::MAX));
        let mut candidates = bytes[offset..]
            .windows(4)
            .enumerate()
            .filter(|(_, sig)| *sig == b"PK\x05\x06")
            .map(|(i, _)| offset + i)
            // Nested stored ZIPs can have their own end records nearby.
            .filter(|i| word(bytes, i + 20).is_ok_and(|n| i + 22 + usize::from(n) == bytes.len()));
        let end = candidates
            .next()
            .ok_or_else(|| eyre!("Missing ZIP end record"))?;
        ensure!(candidates.next().is_none(), "Ambiguous ZIP end records");
        let eocd = take(bytes, end, 22)?;
        ensure!(
            !bytes[end + 22..].windows(4).any(|w| w == b"PK\x05\x06"),
            "Ambiguous ZIP comment"
        );
        ensure!(
            end < 20 || bytes[end - 20..end - 16] != *b"PK\x06\x07",
            "ZIP64 archives are unsupported"
        );
        let entries = usize::from(word(eocd, 10)?);
        ensure!(
            dword(eocd, 4)? == 0 && usize::from(word(eocd, 8)?) == entries,
            "Split archives are unsupported"
        );
        ensure!(
            entries <= MAX_ENTRIES,
            "JAR exceeds {MAX_ENTRIES} ZIP entries"
        );
        let size = usize::try_from(dword(eocd, 12)?)?;
        let central = usize::try_from(dword(eocd, 16)?)?;
        ensure!(
            size <= MAX_CENTRAL && central.checked_add(size) == Some(end),
            "Invalid or oversized ZIP directory"
        );
        let mut at = central;
        let mut records = Vec::with_capacity(entries);
        let mut expanded = 0;
        let mut header_budget = central;
        for index in 0..entries {
            cancel.bail_if_cancelled()?;
            let (record, len) = Record::read(bytes, at, index, &mut header_budget)?;
            ensure!(
                record.expanded <= MAX_ENTRY,
                "Entry {:?} exceeds 32 MiB",
                record.name
            );
            expanded += record.expanded;
            ensure!(expanded <= MAX_EXPANDED, "JAR expands beyond 512 MiB");
            records.push(record);
            at += len;
        }
        ensure!(at == end, "ZIP entry count disagrees with its directory");
        Self::validate_ranges(bytes, central, &mut records)?;
        Ok(Self {
            central,
            records,
            expanded,
        })
    }

    fn validate_ranges(bytes: &[u8], central: usize, records: &mut [Record]) -> Result<()> {
        records.sort_unstable_by_key(|record| record.local);
        let mut next = 0;
        for (order, record) in records.iter_mut().enumerate() {
            ensure!(
                record.local == next && record.data.end <= central,
                "Overlapping or unaccounted ZIP data at {:?}",
                record.name
            );
            next = record.data.end;
            let flags = word(bytes, record.local + 6)?;
            if flags & 8 != 0 {
                let descriptor = take(bytes, next, 12)?;
                // Some writers omit the optional descriptor signature.
                if descriptor.starts_with(b"PK\x07\x08") && dword(descriptor, 0)? != record.crc {
                    next += 4;
                }
                ensure!(
                    dword(bytes, next)? == record.crc
                        && usize::try_from(dword(bytes, next + 4)?)? == record.data.len()
                        && usize::try_from(dword(bytes, next + 8)?)? == record.expanded,
                    "Invalid ZIP data descriptor for {:?}",
                    record.name
                );
                next += 12;
            }
            record.order = order;
        }
        ensure!(
            next == central,
            "ZIP contains unexpected data before its directory"
        );
        Ok(())
    }
}

impl Record {
    fn read(
        bytes: &[u8],
        at: usize,
        index: usize,
        header_budget: &mut usize,
    ) -> Result<(Self, usize)> {
        let cd = take(bytes, at, 46)?;
        ensure!(
            &cd[..4] == b"PK\x01\x02" && word(cd, 34)? == 0,
            "Invalid central ZIP header"
        );
        let n = usize::from(word(cd, 28)?);
        let len = 46 + n + usize::from(word(cd, 30)?) + usize::from(word(cd, 32)?);
        let cd = take(bytes, at, len)?;
        let raw = &cd[46..46 + n];
        let name = path(raw)?;
        let flags = word(cd, 8)?;
        let method = word(cd, 10)?;
        ensure!(
            flags & !0x080e == 0 && matches!(method, 0 | 8),
            "Encrypted or unsupported ZIP encoding for {name:?}"
        );
        let crc = dword(cd, 16)?;
        let compressed = usize::try_from(dword(cd, 20)?)?;
        let expanded = usize::try_from(dword(cd, 24)?)?;
        ensure!(
            method != 0 || compressed == expanded,
            "Stored entry has conflicting sizes"
        );
        let directory = name.ends_with('/');
        ensure!(
            !directory || expanded == 0,
            "Directory {name:?} has a payload"
        );
        let local = usize::try_from(dword(cd, 42)?)?;
        let header = take(bytes, local, 30)?;
        ensure!(
            &header[..4] == b"PK\x03\x04"
                && word(header, 6)? == flags
                && word(header, 8)? == method
                && usize::from(word(header, 26)?) == n,
            "Conflicting local ZIP header for {name:?}"
        );
        let header = take(bytes, local, 30 + n + usize::from(word(header, 28)?))?;
        ensure!(
            &header[30..30 + n] == raw,
            "Conflicting ZIP entry name for {name:?}"
        );
        ensure!(
            cd[16..28] == header[14..26] || (flags & 8 != 0 && header[14..26] == [0; 12]),
            "Conflicting ZIP sizes or CRC for {name:?}"
        );
        // Repeated offsets are rejected below. Bound the work hashing local
        // fields before the complete, sorted list of offsets is available.
        *header_budget = header_budget
            .checked_sub(header.len())
            .ok_or_else(|| eyre!("Overlapping ZIP headers"))?;
        let start = local + header.len();
        let end = start
            .checked_add(compressed)
            .ok_or_else(|| eyre!("Invalid ZIP size"))?;
        let mut digest = Sha256::new();
        // Exclude payload-derived sizes, checksums and absolute offsets so
        // growing an earlier file doesn't label all later files as repackaged.
        for part in [
            &cd[4..16],
            &cd[28..42],
            &cd[46..],
            &header[4..14],
            &header[26..],
        ] {
            digest.update(part);
        }
        Ok((
            Self {
                name: name.to_owned(),
                directory,
                local,
                data: start..end,
                expanded,
                crc,
                method,
                time: word(cd, 12)?,
                date: word(cd, 14)?,
                mode: dword(cd, 38)?,
                header: format!("{:x}", digest.finalize()),
                index,
                order: 0,
            },
            len,
        ))
    }
}
