use gix::ObjectId;
use gix::Repository;
use gix::objs::Data;
use gix::progress::Discard;
use gix::zlib::Compression;
use gix_pack::Bundle;
use gix_pack::bundle::write::Options;
use gix_pack::data::Version;
use gix_pack::data::output::Count;
use gix_pack::data::output::Entry;
use gix_pack::data::output::bytes::FromEntriesIter;
use std::fs;
use std::iter;
use std::sync::atomic::AtomicBool;

/// Write new objects from gix's in-memory store to verified, indexed Git packs.
/// Flush batches of blobs to limit retained content when comparing big folders.
#[derive(Debug)]
pub(super) struct SnapshotPack<'a> {
    pub(super) repo: &'a Repository,
    buffered: usize,
}

impl<'a> SnapshotPack<'a> {
    pub(super) fn new(repo: &'a Repository) -> Self {
        Self { repo, buffered: 0 }
    }

    pub(super) fn add(&mut self, bytes: &[u8]) -> eyre::Result<ObjectId> {
        let id = self.repo.write_blob(bytes)?.detach();
        self.buffered += bytes.len();
        if self.buffered >= 16 * 1024 * 1024 || self.repo.objects.num_objects_in_memory() >= 8192 {
            self.flush()?;
        }
        Ok(id)
    }

    pub(super) fn flush(&mut self) -> eyre::Result<()> {
        let mut objects = self
            .repo
            .objects
            .reset_object_memory()
            .ok_or_else(|| eyre::eyre!("snapshot requires Git object memory"))?;
        self.buffered = 0;
        if objects.is_empty() {
            return Ok(());
        }
        let hash = self.repo.object_hash();
        let mut entries = Vec::with_capacity(objects.len());
        let mut capacity = 0;
        for (id, (kind, bytes)) in objects.drain() {
            let entry = Entry::from_data(
                &Count::from_data(id, None),
                &Data::new(&bytes, kind, hash),
                Compression::BEST_SPEED,
            )?;
            capacity += entry.compressed_data.len();
            entries.push(entry);
        }
        entries.sort_unstable_by_key(|entry| entry.id);
        let count = u32::try_from(entries.len())?;
        let mut writer = FromEntriesIter::new(
            iter::once(Ok(entries)),
            Vec::with_capacity(capacity),
            count,
            Version::V2,
            hash,
        );
        for chunk in writer.by_ref() {
            chunk?;
        }
        let bytes = writer.into_write();
        let directory = self.repo.git_dir().join("objects/pack");
        let bundle = Bundle::write_to_directory(
            &mut bytes.as_slice(),
            Some(&directory),
            &mut Discard,
            &AtomicBool::new(false),
            None::<Repository>,
            hash,
            Options::default(),
        )?;
        // Only the caller's private, unpublished snapshot can own these packs.
        if let Some(marker) = bundle.keep_path {
            fs::remove_file(marker)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gix::ThreadSafeRepository;
    use gix::create;
    use gix::open;
    use tempfile::TempDir;

    #[test]
    fn repeated_blobs_survive_multiple_flushes_and_a_reopen() -> eyre::Result<()> {
        let dir = TempDir::new()?;
        let repo: Repository = ThreadSafeRepository::init_opts(
            dir.path(),
            create::Kind::Bare,
            create::Options::default(),
            open::Options::isolated(),
        )?
        .into();
        let repo = repo.with_object_memory();
        let mut pack = SnapshotPack::new(&repo);
        let first = pack.add(b"one")?;
        assert_eq!(first, pack.add(b"one")?);
        assert_eq!(repo.objects.num_objects_in_memory(), 1);
        pack.flush()?;
        assert_eq!(repo.objects.num_objects_in_memory(), 0);
        let second = pack.add(b"two")?;
        assert_eq!(first, pack.add(b"one")?);
        pack.flush()?;
        pack.flush()?;
        let reopened = gix::open_opts(dir.path(), open::Options::isolated())?;
        assert_eq!(reopened.find_blob(first)?.data, b"one");
        assert_eq!(reopened.find_blob(second)?.data, b"two");
        let mut extensions = fs::read_dir(dir.path().join("objects/pack"))?
            .map(|entry| entry.map(|e| e.path().extension().unwrap().to_owned()))
            .collect::<Result<Vec<_>, _>>()?;
        extensions.sort();
        assert_eq!(extensions, ["idx", "idx", "pack", "pack"]);
        Ok(())
    }
}
