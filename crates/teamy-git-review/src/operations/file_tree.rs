use super::ChangedFileReport;
use super::TreeEntry;
use super::TreeRow;
use crate::domain::ExplorerSort;
use crate::domain::RepoRelativePath;
use std::collections::BTreeSet;

/// A flat preorder traversal keeps very deep Git paths off the call stack.
#[derive(Clone, Debug, Default)]
pub struct FileTree {
    rows: Vec<TreeRow>,
}

impl FileTree {
    #[must_use]
    pub fn new(files: &[ChangedFileReport]) -> Self {
        Self::build(files.iter().map(TreeRow::from).collect())
    }

    pub(super) fn build(mut files: Vec<TreeRow>) -> Self {
        files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        let mut raw: Vec<TreeRow> = Vec::with_capacity(files.len());
        let mut open: Vec<usize> = Vec::new();
        for mut file in files {
            let parents = file.path.parent_dirs();
            while let Some(&i) = open.last() {
                if parents.get(open.len() - 1) == Some(&raw[i].path) {
                    break;
                }
                open.pop();
            }
            for path in parents.into_iter().skip(open.len()) {
                raw.push(TreeRow::folder(path, open.len()));
                open.push(raw.len() - 1);
            }
            for &i in &open {
                raw[i].add(&file);
            }
            file.depth = open.len();
            raw.push(file);
        }
        Self::compact(raw)
    }

    fn compact(raw: Vec<TreeRow>) -> Self {
        let mut rows = Vec::with_capacity(raw.len());
        let mut pending = raw.into_iter().peekable();
        let mut parents: Vec<(usize, usize)> = Vec::new();
        while let Some(mut row) = pending.next() {
            while parents.last().is_some_and(|&(depth, _)| depth >= row.depth) {
                parents.pop();
            }
            let depth = parents.len();
            if row.is_folder() {
                // Same leaf count and one level deeper means there is no
                // sibling file or directory to expose at this level.
                while let Some(child) = pending.next_if(|next| {
                    next.is_folder()
                        && next.depth == row.depth + 1
                        && next.file_count == row.file_count
                }) {
                    row = child;
                }
                let prefix = parents.last().map_or(0, |&(_, len)| len + 1);
                row.path.as_str()[prefix..].clone_into(&mut row.label);
                parents.push((row.depth, row.path.as_str().len()));
            }
            row.depth = depth;
            rows.push(row);
        }
        Self { rows }
    }

    /// A collapsed subtree does not change file order or progress totals.
    /// Pass None to inspect every row without changing the saved expansion.
    #[must_use]
    pub fn visible(&self, expanded: Option<&[RepoRelativePath]>) -> Vec<TreeRow> {
        self.walk(expanded)
            .map(|(entry, closed)| {
                let mut row = entry.clone();
                if closed {
                    row.entry = TreeEntry::Folder { expanded: false };
                }
                row
            })
            .collect()
    }

    /// Order a flat list or a compact tree, retaining folder ancestry.
    #[must_use]
    pub fn sorted_visible(
        &self,
        expanded: Option<&[RepoRelativePath]>,
        sort: ExplorerSort,
        flat: bool,
    ) -> Vec<TreeRow> {
        let mut rows = self.visible(expanded);
        let rank = |row: &TreeRow| match row.entry {
            TreeEntry::Folder { .. } => 0,
            TreeEntry::File { change_kind } => sort.rank(change_kind),
        };
        if flat {
            rows.retain(|row| !row.is_folder());
            rows.sort_unstable_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.path.cmp(&b.path)));
        } else if !sort.is_name() {
            // Reorder siblings, not the preorder array: a folder and its
            // descendants must remain contiguous after sorting.
            let mut children = vec![Vec::new(); rows.len() + 1];
            let mut parents = vec![0];
            for (index, row) in rows.iter().enumerate() {
                parents.truncate(row.depth + 1);
                if let Some(&parent) = parents.last() {
                    children[parent].push(index);
                }
                if row.is_folder() {
                    parents.push(index + 1);
                }
            }
            for group in &mut children {
                group.sort_unstable_by(|&a, &b| {
                    rank(&rows[a])
                        .cmp(&rank(&rows[b]))
                        .then_with(|| rows[a].path.cmp(&rows[b].path))
                });
            }
            let mut stack = Vec::new();
            stack.extend(children[0].iter().rev().copied());
            let mut ordered = Vec::with_capacity(rows.len());
            while let Some(index) = stack.pop() {
                ordered.push(rows[index].clone());
                stack.extend(children[index + 1].iter().rev().copied());
            }
            return ordered;
        }
        rows
    }

    /// Resolve movement without cloning the tree or its evidence.
    pub(super) fn order<'a>(
        &'a self,
        expanded: Option<&'a [RepoRelativePath]>,
    ) -> impl Iterator<Item = (&'a RepoRelativePath, bool)> {
        self.walk(expanded)
            .filter(move |(row, _)| expanded.is_some() || !row.is_folder())
            .map(|(row, _)| (&row.path, row.is_folder()))
    }

    fn walk<'a>(
        &'a self,
        expanded: Option<&'a [RepoRelativePath]>,
    ) -> impl Iterator<Item = (&'a TreeRow, bool)> {
        let expanded = expanded.map(|dirs| dirs.iter().collect::<BTreeSet<_>>());
        let mut closed_at = None;
        self.rows.iter().filter_map(move |entry| {
            if closed_at.is_some_and(|depth| entry.depth > depth) {
                return None;
            }
            let closed = entry.is_folder()
                && expanded
                    .as_ref()
                    .is_some_and(|dirs| !dirs.contains(&entry.path));
            closed_at = closed.then_some(entry.depth);
            Some((entry, closed))
        })
    }

    /// A prefix inside a compacted chain names the same visible folder.
    pub(super) fn directory(&self, requested: &RepoRelativePath) -> Option<&RepoRelativePath> {
        self.rows
            .iter()
            .find(|row| row.is_folder() && row.path.at_or_below(requested))
            .map(|row| &row.path)
    }

    pub(super) fn directories(&self) -> Vec<RepoRelativePath> {
        self.rows
            .iter()
            .filter(|r| r.is_folder())
            .flat_map(|r| {
                let mut dirs = r.path.parent_dirs();
                dirs.push(r.path.clone());
                dirs
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::FileChangeKind;

    fn path(raw: &str) -> RepoRelativePath {
        RepoRelativePath::parse(raw).unwrap()
    }

    fn file(name: &str) -> TreeRow {
        let mut row = TreeRow::file(&path(name), FileChangeKind::Modified);
        row.added_line_count = 3;
        row.deleted_line_count = 4;
        row.reviewed_count = usize::from(name.ends_with('A'));
        row
    }

    #[test]
    fn compact_tree_preserves_siblings_rollups_and_full_paths() {
        let tree = FileTree::build(
            [
                "src/α/b/C",
                "src/α/b/B",
                "src/α/legacy/A",
                "src-other/one/X",
                "plain",
            ]
            .map(file)
            .to_vec(),
        );
        let folded = tree.visible(Some(&[]));
        let names = |rows: &[TreeRow]| {
            rows.iter()
                .map(|r| (r.label.clone(), r.depth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&folded),
            [
                ("plain".into(), 0),
                ("src-other/one".into(), 0),
                ("src/α".into(), 0)
            ]
        );
        let src = &folded[2];
        assert_eq!(
            (
                src.file_count,
                src.reviewed_count,
                src.added_line_count,
                src.deleted_line_count
            ),
            (3, 1, 9, 12)
        );
        assert_eq!(tree.directory(&path("src")), Some(&path("src/α")));
        assert_eq!(tree.directory(&path("src/α/b/B")), None);
        assert_eq!(tree.directory(&path("sr")), None);
        let visible = tree.visible(Some(&[path("src/α"), path("src/α/b")]));
        assert_eq!(
            names(&visible[3..]),
            [
                ("b".into(), 1),
                ("B".into(), 2),
                ("C".into(), 2),
                ("legacy".into(), 1)
            ]
        );
        assert_eq!(tree.visible(Some(&tree.directories())), tree.visible(None));
        let json = facet_json::to_string(&visible).unwrap();
        assert_eq!(
            facet_json::from_str::<Vec<TreeRow>>(&json).unwrap(),
            visible
        );
    }

    #[test]
    fn sort_by_status_preserves_tree_ancestry_and_orders_flat_matches() {
        let changed = |name, kind| TreeRow::file(&path(name), kind);
        let tree = FileTree::build(vec![
            changed("a/alpha", FileChangeKind::Deleted),
            changed("a/beta", FileChangeKind::Added),
            changed("b/alpha", FileChangeKind::Modified),
            changed("root", FileChangeKind::Added),
        ]);
        let names = |rows: Vec<TreeRow>| {
            rows.into_iter()
                .map(|row| row.path.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(tree.sorted_visible(None, ExplorerSort::Name, true)),
            ["a/alpha", "a/beta", "b/alpha", "root"]
        );
        assert_eq!(
            names(tree.sorted_visible(None, ExplorerSort::Status, true)),
            ["a/beta", "root", "b/alpha", "a/alpha"]
        );
        assert_eq!(
            names(tree.sorted_visible(None, ExplorerSort::Status, false)),
            ["a", "a/beta", "a/alpha", "b", "b/alpha", "root"]
        );
        assert_eq!(
            names(tree.sorted_visible(Some(&[path("a")]), ExplorerSort::Status, false)),
            ["a", "a/beta", "a/alpha", "b", "root"]
        );
    }

    #[test]
    fn replacing_a_file_with_a_directory_keeps_both_nodes() {
        let tree = FileTree::build(
            ["a", "a.txt", "a/b", "a/b/child/file", "b/c"]
                .map(file)
                .to_vec(),
        );
        let all = tree.visible(None);
        let pairs = all
            .iter()
            .map(|r| (r.path.as_str(), r.is_folder()))
            .collect::<Vec<_>>();
        assert_eq!(
            pairs,
            [
                ("a", false),
                ("a.txt", false),
                ("a", true),
                ("a/b", false),
                ("a/b/child", true),
                ("a/b/child/file", false),
                ("b", true),
                ("b/c", false)
            ]
        );
        assert_eq!(tree.directory(&path("a/b")), Some(&path("a/b/child")));
        assert_eq!(tree.visible(Some(&[])).len(), 4);
    }
}
