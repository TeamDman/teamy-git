use super::snapshot_path::Input;
use eyre::WrapErr;
use gix::objs::tree::EntryKind;
use std::fs;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;

/// The first chunk of a file and, only for large inputs, its still-open tail.
/// Finish one pair on the writer thread instead of buffering entire large files.
#[derive(Debug)]
pub(super) struct SnapshotRead {
    kind: EntryKind,
    bytes: Vec<u8>,
    tail: Option<(File, PathBuf)>,
}

impl SnapshotRead {
    const LIMIT: u64 = 256 * 1024;

    pub fn begin((path, kind): &Input) -> eyre::Result<Self> {
        let kind = *kind;
        if kind == EntryKind::Link {
            let target = fs::read_link(path)
                .wrap_err_with(|| format!("Cannot read link {}", path.display()))?;
            let name = target
                .to_str()
                .ok_or_else(|| eyre::eyre!("Path is not UTF-8: {}", target.display()))?;
            return Ok(Self {
                kind,
                bytes: name.as_bytes().to_vec(),
                tail: None,
            });
        }
        let describe = || format!("Cannot read {}", path.display());
        let mut file = File::open(path).wrap_err_with(describe)?;
        let mut bytes = Vec::new();
        let mut first = (&mut file).take(Self::LIMIT);
        first.read_to_end(&mut bytes).wrap_err_with(describe)?;
        let tail = (first.limit() == 0).then(|| (file, path.clone()));
        Ok(Self { kind, bytes, tail })
    }

    pub fn finish(input: Option<Self>) -> eyre::Result<Option<(EntryKind, Vec<u8>)>> {
        let Some(mut input) = input else {
            return Ok(None);
        };
        if let Some((mut file, path)) = input.tail {
            file.read_to_end(&mut input.bytes)
                .wrap_err_with(|| format!("Cannot read {}", path.display()))?;
        }
        Ok(Some((input.kind, input.bytes)))
    }
}
