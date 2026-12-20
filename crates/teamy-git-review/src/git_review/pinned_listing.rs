use super::GitReviewError as Error;
use super::GitReviewReader;
use crate::domain::GitObjectId;
use crate::domain::PathQuery;
use crate::domain::PinnedEntry;
use crate::domain::PinnedEntryKind as Kind;
use crate::domain::RepoRelativePath;
use gix::bstr::BStr;
use gix::bstr::ByteSlice;
use gix::objs::tree::EntryKind;
use gix::objs::tree::EntryRef;
use gix::traverse::tree::Recorder;
use gix::traverse::tree::Visit;
use gix::traverse::tree::visit::Action;
use std::ops::ControlFlow;

/// Keep only one page. gix's recorder tracks the path stack, never the
/// complete set of entries or their blob contents.
#[derive(Debug)]
pub(crate) struct PinnedListing {
    current: Recorder,
    query: PathQuery,
    offset: usize,
    limit: usize,
    pub count: usize,
    pub skipped: usize,
    pub entries: Vec<PinnedEntry>,
    error: Option<Error>,
}

impl GitReviewReader {
    pub(crate) fn list_pinned(
        &self,
        head: &GitObjectId,
        directory: Option<&RepoRelativePath>,
        query: PathQuery,
        recursive: bool,
        offset: usize,
        limit: usize,
    ) -> Result<PinnedListing, Error> {
        let mut current = Recorder::default();
        let tree = if let Some(path) = directory {
            let Some((mode, id)) = self.path_entry(head, path)? else {
                return Err(Error::invalid(format!(
                    "directory {path} is missing from the pinned commit"
                )));
            };
            if !mode.is_tree() {
                return Err(Error::invalid(format!("{path} is not a directory")));
            }
            current.push_path_component(path.as_str().into());
            self.repository()
                .find_tree(id)
                .map_err(Error::read("open pinned directory"))?
        } else {
            self.tree(head)?
        };
        let mut result = PinnedListing {
            current,
            query,
            offset,
            limit,
            count: 0,
            skipped: 0,
            entries: Vec::new(),
            error: None,
        };
        if recursive {
            // Depth-first traversal restores the initial path before reading the tree.
            result.push_back_tracked_path_component("".into());
            tree.traverse()
                .depthfirst(&mut result)
                .map_err(Error::read("walk pinned tree"))?;
            if let Some(error) = result.error {
                return Err(error);
            }
        } else {
            // Folders first, preserving Git order within each group. Reuse
            // the same tree bytes for both passes, including large directories.
            for folders in [true, false] {
                for entry in tree.iter() {
                    let entry = entry.map_err(Error::read("list pinned directory"))?;
                    if entry.mode().is_tree() != folders {
                        continue;
                    }
                    result.push_path_component(entry.filename());
                    result.observe(&entry.detach())?;
                    result.pop_path_component();
                }
            }
        }
        Ok(result)
    }
}

impl PinnedListing {
    fn path(&self) -> Option<RepoRelativePath> {
        RepoRelativePath::parse(self.current.path().to_str().ok()?).ok()
    }

    fn observe(&mut self, entry: &EntryRef<'_>) -> Result<(), Error> {
        let kind = match entry.mode.kind() {
            EntryKind::Tree => Kind::Directory,
            EntryKind::Blob => Kind::File,
            EntryKind::BlobExecutable => Kind::Executable,
            EntryKind::Link | EntryKind::Commit => {
                self.skipped += 1;
                return Ok(());
            }
        };
        let Some(path) = self.path() else {
            self.skipped += 1;
            return Ok(());
        };
        if !self.query.matches(&path, None) {
            return Ok(());
        }
        self.count += 1;
        if self.count > self.offset && self.entries.len() < self.limit {
            let object_id = GitObjectId::parse(entry.oid.to_string())
                .map_err(|e| Error::invalid(e.to_string()))?;
            self.entries.push(PinnedEntry {
                number: self.count,
                path,
                kind,
                object_id,
            });
        }
        Ok(())
    }
}

impl Visit for PinnedListing {
    fn pop_back_tracked_path_and_set_current(&mut self) {
        self.current.pop_back_tracked_path_and_set_current();
    }
    fn pop_front_tracked_path_and_set_current(&mut self) {
        self.current.pop_front_tracked_path_and_set_current();
    }
    fn push_back_tracked_path_component(&mut self, component: &BStr) {
        self.current.push_back_tracked_path_component(component);
    }
    fn push_path_component(&mut self, component: &BStr) {
        self.current.push_path_component(component);
    }
    fn pop_path_component(&mut self) {
        self.current.pop_path_component();
    }

    fn visit_tree(&mut self, _entry: &EntryRef<'_>) -> Action {
        let valid = self.path().is_some();
        if !valid {
            self.skipped += 1;
        }
        ControlFlow::Continue(valid)
    }

    fn visit_nontree(&mut self, entry: &EntryRef<'_>) -> Action {
        if let Err(error) = self.observe(entry) {
            self.error = Some(error);
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(true)
    }
}
