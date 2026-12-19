use super::snapshot_read::SnapshotRead;
use crate::domain::RepoRelativePath;
use gix::objs::tree::EntryKind;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

pub(super) type Input = (PathBuf, EntryKind);
type Blob = (EntryKind, Vec<u8>);

#[derive(Debug)]
pub(super) struct SnapshotPath {
    pub relative: RepoRelativePath,
    pub base: Option<Input>,
    pub head: Option<Input>,
}

impl SnapshotPath {
    /// Read independent paths concurrently, keeping pack creation and error
    /// reporting in the same order as the serial walk. Each worker can have
    /// one pair queued and one in hand. At 256 KiB per side this limits the
    /// extra file content to 8 MiB, even for a folder of large binaries.
    pub fn visit(
        paths: &[Self],
        mut consume: impl FnMut(&RepoRelativePath, Option<Blob>, Option<Blob>) -> eyre::Result<()>,
    ) -> eyre::Result<()> {
        let workers = (paths.len() / 32)
            .min(8)
            .min(thread::available_parallelism().map_or(1, usize::from));
        if workers < 2 {
            for path in paths {
                let (before, after) = path.read()?;
                consume(
                    &path.relative,
                    SnapshotRead::finish(before)?,
                    SnapshotRead::finish(after)?,
                )?;
            }
            return Ok(());
        }
        thread::scope(|scope| {
            let mut receivers = Vec::with_capacity(workers);
            for offset in 0..workers {
                let (tx, rx) = mpsc::sync_channel(1);
                receivers.push(rx);
                // Dropping the receivers on a read or write error also stops the workers.
                thread::Builder::new()
                    .name("snapshot-read".into())
                    .spawn_scoped(scope, move || {
                        for path in paths.iter().skip(offset).step_by(workers) {
                            if tx.send(path.read()).is_err() {
                                break;
                            }
                        }
                    })?;
            }
            for (path, rx) in paths.iter().zip(receivers.iter().cycle()) {
                let (before, after) = rx.recv()??;
                consume(
                    &path.relative,
                    SnapshotRead::finish(before)?,
                    SnapshotRead::finish(after)?,
                )?;
            }
            Ok(())
        })
    }

    fn read(&self) -> eyre::Result<(Option<SnapshotRead>, Option<SnapshotRead>)> {
        Ok((
            self.base.as_ref().map(SnapshotRead::begin).transpose()?,
            self.head.as_ref().map(SnapshotRead::begin).transpose()?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn prefetch_preserves_bytes_across_the_chunk_boundary_and_stops_on_errors() -> eyre::Result<()>
    {
        let tmp = TempDir::new()?;
        let mut paths = Vec::new();
        let mut expected = Vec::new();
        for size in [0_usize, 1, 262_143, 262_144, 262_145, 530_019] {
            let path = tmp.path().join(size.to_string());
            let content = (0..size)
                .map(|i| u8::try_from(i % 251).unwrap())
                .collect::<Vec<_>>();
            fs::write(&path, &content)?;
            expected.push((path, content));
        }
        for index in 0_usize..300 {
            let name = format!("item-{index}");
            paths.push(SnapshotPath {
                relative: RepoRelativePath::parse(name)?,
                base: Some((expected[index % expected.len()].0.clone(), EntryKind::Blob)),
                head: (index.is_multiple_of(2))
                    .then(|| (expected[1].0.clone(), EntryKind::BlobExecutable)),
            });
        }
        let mut seen: usize = 0;
        SnapshotPath::visit(&paths, |path, before, after| {
            assert_eq!(path.as_str(), format!("item-{seen}"));
            let (kind, data) = before.unwrap();
            assert_eq!(kind, EntryKind::Blob);
            assert_eq!(data, expected[seen % expected.len()].1);
            assert_eq!(
                after,
                (seen.is_multiple_of(2)).then(|| (EntryKind::BlobExecutable, vec![0]))
            );
            seen += 1;
            Ok(())
        })?;
        assert_eq!(seen, paths.len());
        let write = SnapshotPath::visit(&paths, |_, _, _| {
            eyre::bail!("stopped after receiving one pair");
        })
        .unwrap_err();
        assert_eq!(write.to_string(), "stopped after receiving one pair");
        for index in [3, 4] {
            paths[index].head = Some((tmp.path().join(format!("absent-{index}")), EntryKind::Blob));
        }
        let read = SnapshotPath::visit(&paths, |_, _, _| Ok(())).unwrap_err();
        assert!(read.to_string().contains("absent-3"));
        Ok(())
    }
}
