use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::collections::HashSet;

/// Column sort selector shared across all nested levels of the folder tree table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TeamyGitFolderSortColumn {
    #[default]
    Name,
    Change,
    ReviewState,
    Added,
    Removed,
    DiffStat,
}

/// Active sort state for the folder tree table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TeamyGitFolderSort {
    pub column: TeamyGitFolderSortColumn,
    pub descending: bool,
}

impl Default for TeamyGitFolderSort {
    fn default() -> Self {
        Self {
            column: TeamyGitFolderSortColumn::Name,
            descending: false,
        }
    }
}

impl TeamyGitFolderSort {
    pub(super) fn toggle(&mut self, column: TeamyGitFolderSortColumn) {
        if self.column == column {
            self.descending = !self.descending;
        } else {
            self.column = column;
            self.descending = matches!(
                column,
                TeamyGitFolderSortColumn::Added
                    | TeamyGitFolderSortColumn::Removed
                    | TeamyGitFolderSortColumn::DiffStat
            );
        }
    }
}

/// Recursive folder-tree node with compressed single-child directory chains and rolled-up counts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct TeamyGitFolderNode {
    pub label: String,
    pub full_path: String,
    pub depth: usize,
    pub subfolders: Vec<Self>,
    pub files: Vec<TeamyGitChangedFileRow>,
    pub file_count: usize,
    pub reviewed_count: usize,
    pub added_lines: usize,
    pub removed_lines: usize,
}

impl TeamyGitFolderNode {
    /// Build a compressed, sorted recursive folder tree from a filtered slice of file rows.
    #[must_use]
    pub(super) fn build_root(rows: &[TeamyGitChangedFileRow], sort: TeamyGitFolderSort) -> Self {
        let mut builder = FolderBuilder::default();
        for row in rows {
            let mut segments = row.path.as_str().split('/').peekable();
            let mut cursor = &mut builder;
            while let Some(part) = segments.next() {
                if segments.peek().is_none() {
                    cursor.files.push(row.clone());
                } else {
                    cursor = cursor.subfolders.entry(part.to_owned()).or_default();
                }
            }
        }
        let mut root = builder.finish(String::new(), String::new());
        for child in &mut root.subfolders {
            child.compress_chains();
        }
        root.finalize_metrics_and_sort(0, sort, true);
        root
    }

    /// Return the shallowest depth among currently visible collapsed folders, if any.
    #[must_use]
    pub(super) fn next_expandable_layer(&self, expanded: &HashSet<String>) -> Option<usize> {
        let mut min_depth = None;
        for child in &self.subfolders {
            child.collect_min_collapsed_depth(expanded, &mut min_depth);
        }
        min_depth
    }

    /// Expand every currently visible collapsed folder at the shallowest collapsed depth.
    pub(super) fn expand_one_layer(&self, expanded: &mut HashSet<String>) -> Option<usize> {
        let target_depth = self.next_expandable_layer(expanded)?;
        let mut to_insert = Vec::new();
        for child in &self.subfolders {
            child.collect_collapsed_at_depth(expanded, target_depth, &mut to_insert);
        }
        for path in to_insert {
            expanded.insert(path);
        }
        Some(target_depth)
    }

    /// Return the deepest depth among currently visible expanded folders, if any.
    #[must_use]
    pub(super) fn deepest_expanded_layer(&self, expanded: &HashSet<String>) -> Option<usize> {
        let mut max_depth = None;
        for child in &self.subfolders {
            child.collect_max_expanded_depth(expanded, &mut max_depth);
        }
        max_depth
    }

    /// Collapse every currently visible expanded folder at the deepest expanded depth.
    pub(super) fn collapse_one_layer(&self, expanded: &mut HashSet<String>) -> Option<usize> {
        let target_depth = self.deepest_expanded_layer(expanded)?;
        let mut to_remove = Vec::new();
        for child in &self.subfolders {
            child.collect_expanded_at_depth(expanded, target_depth, &mut to_remove);
        }
        for path in to_remove {
            expanded.remove(&path);
        }
        Some(target_depth)
    }

    fn compress_chains(&mut self) {
        while self.files.is_empty() && self.subfolders.len() == 1 {
            let child = self.subfolders.remove(0);
            if self.label.is_empty() {
                self.label = child.label;
            } else {
                self.label.push('/');
                self.label.push_str(&child.label);
            }
            self.full_path = child.full_path;
            self.subfolders = child.subfolders;
            self.files = child.files;
        }
        for child in &mut self.subfolders {
            child.compress_chains();
        }
    }

    fn finalize_metrics_and_sort(&mut self, depth: usize, sort: TeamyGitFolderSort, is_root: bool) {
        self.depth = depth;
        let child_depth = if is_root { 0 } else { depth + 1 };
        let mut file_count = self.files.len();
        let mut reviewed_count = self.files.iter().filter(|row| row.is_reviewed()).count();
        let mut added_lines: usize = self.files.iter().map(|row| row.added_lines).sum();
        let mut removed_lines: usize = self.files.iter().map(|row| row.removed_lines).sum();

        for child in &mut self.subfolders {
            child.finalize_metrics_and_sort(child_depth, sort, false);
            file_count += child.file_count;
            reviewed_count += child.reviewed_count;
            added_lines += child.added_lines;
            removed_lines += child.removed_lines;
        }

        self.file_count = file_count;
        self.reviewed_count = reviewed_count;
        self.added_lines = added_lines;
        self.removed_lines = removed_lines;

        self.subfolders.sort_by(|a, b| compare_folders(a, b, sort));
        self.files.sort_by(|a, b| compare_files(a, b, sort));
    }

    fn collect_min_collapsed_depth(&self, expanded: &HashSet<String>, best: &mut Option<usize>) {
        if !expanded.contains(&self.full_path) {
            *best = Some(best.map_or(self.depth, |current| current.min(self.depth)));
            return;
        }
        for child in &self.subfolders {
            child.collect_min_collapsed_depth(expanded, best);
        }
    }

    fn collect_collapsed_at_depth(
        &self,
        expanded: &HashSet<String>,
        target_depth: usize,
        out: &mut Vec<String>,
    ) {
        if !expanded.contains(&self.full_path) {
            if self.depth == target_depth {
                out.push(self.full_path.clone());
            }
            return;
        }
        if self.depth < target_depth {
            for child in &self.subfolders {
                child.collect_collapsed_at_depth(expanded, target_depth, out);
            }
        }
    }

    fn collect_max_expanded_depth(&self, expanded: &HashSet<String>, best: &mut Option<usize>) {
        if !expanded.contains(&self.full_path) {
            return;
        }
        *best = Some(best.map_or(self.depth, |current| current.max(self.depth)));
        for child in &self.subfolders {
            child.collect_max_expanded_depth(expanded, best);
        }
    }

    fn collect_expanded_at_depth(
        &self,
        expanded: &HashSet<String>,
        target_depth: usize,
        out: &mut Vec<String>,
    ) {
        if !expanded.contains(&self.full_path) {
            return;
        }
        if self.depth == target_depth {
            out.push(self.full_path.clone());
        } else if self.depth < target_depth {
            for child in &self.subfolders {
                child.collect_expanded_at_depth(expanded, target_depth, out);
            }
        }
    }
}

#[derive(Default)]
struct FolderBuilder {
    subfolders: BTreeMap<String, Self>,
    files: Vec<TeamyGitChangedFileRow>,
}

impl FolderBuilder {
    fn finish(self, label: String, full_path: String) -> TeamyGitFolderNode {
        let subfolders = self
            .subfolders
            .into_iter()
            .map(|(name, child)| {
                let child_path = if full_path.is_empty() {
                    name.clone()
                } else {
                    format!("{full_path}/{name}")
                };
                child.finish(name, child_path)
            })
            .collect();
        TeamyGitFolderNode {
            label,
            full_path,
            depth: 0,
            subfolders,
            files: self.files,
            file_count: 0,
            reviewed_count: 0,
            added_lines: 0,
            removed_lines: 0,
        }
    }
}

fn compare_folders(
    a: &TeamyGitFolderNode,
    b: &TeamyGitFolderNode,
    sort: TeamyGitFolderSort,
) -> Ordering {
    let order = match sort.column {
        TeamyGitFolderSortColumn::Name | TeamyGitFolderSortColumn::Change => a
            .label
            .to_ascii_lowercase()
            .cmp(&b.label.to_ascii_lowercase())
            .then_with(|| a.full_path.cmp(&b.full_path)),
        TeamyGitFolderSortColumn::ReviewState => {
            let a_done = a.reviewed_count == a.file_count && a.file_count > 0;
            let b_done = b.reviewed_count == b.file_count && b.file_count > 0;
            a_done
                .cmp(&b_done)
                .then_with(|| a.reviewed_count.cmp(&b.reviewed_count))
                .then_with(|| a.label.cmp(&b.label))
        }
        TeamyGitFolderSortColumn::Added => a
            .added_lines
            .cmp(&b.added_lines)
            .then_with(|| a.label.cmp(&b.label)),
        TeamyGitFolderSortColumn::Removed => a
            .removed_lines
            .cmp(&b.removed_lines)
            .then_with(|| a.label.cmp(&b.label)),
        TeamyGitFolderSortColumn::DiffStat => a
            .added_lines
            .saturating_add(a.removed_lines)
            .cmp(&b.added_lines.saturating_add(b.removed_lines))
            .then_with(|| a.label.cmp(&b.label)),
    };
    if sort.descending {
        order.reverse()
    } else {
        order
    }
}

fn compare_files(
    a: &TeamyGitChangedFileRow,
    b: &TeamyGitChangedFileRow,
    sort: TeamyGitFolderSort,
) -> Ordering {
    let order = match sort.column {
        TeamyGitFolderSortColumn::Name => a
            .file
            .to_ascii_lowercase()
            .cmp(&b.file.to_ascii_lowercase())
            .then_with(|| a.path.cmp(&b.path)),
        TeamyGitFolderSortColumn::Change => {
            a.change.cmp(&b.change).then_with(|| a.file.cmp(&b.file))
        }
        TeamyGitFolderSortColumn::ReviewState => a
            .review_state
            .cmp(&b.review_state)
            .then_with(|| a.file.cmp(&b.file)),
        TeamyGitFolderSortColumn::Added => a
            .added_lines
            .cmp(&b.added_lines)
            .then_with(|| a.file.cmp(&b.file)),
        TeamyGitFolderSortColumn::Removed => a
            .removed_lines
            .cmp(&b.removed_lines)
            .then_with(|| a.file.cmp(&b.file)),
        TeamyGitFolderSortColumn::DiffStat => a
            .diff_stat
            .total()
            .cmp(&b.diff_stat.total())
            .then_with(|| a.file.cmp(&b.file)),
    };
    if sort.descending {
        order.reverse()
    } else {
        order
    }
}

#[cfg(test)]
mod tests {
    use super::super::teamy_git_diff_stat::TeamyGitDiffStat;
    use super::*;
    use crate::domain::RepoRelativePath;

    fn row(
        path: &str,
        change: &str,
        reviewed: bool,
        added: usize,
        removed: usize,
    ) -> TeamyGitChangedFileRow {
        let path = RepoRelativePath::parse(path).unwrap();
        let file = path.file_name().to_owned();
        let folder = path
            .as_str()
            .rsplit_once('/')
            .map_or("Root", |(d, _)| d)
            .to_owned();
        TeamyGitChangedFileRow {
            session_id: "sess-1".to_owned(),
            change: change.to_owned(),
            file,
            review_state: if reviewed {
                "Reviewed".to_owned()
            } else {
                "Pending".to_owned()
            },
            added_lines: added,
            removed_lines: removed,
            diff_stat: TeamyGitDiffStat::new(added, removed),
            folder,
            detail: String::new(),
            path,
        }
    }

    #[test]
    fn compresses_single_child_chains_and_expands_collapses_layer_by_layer() {
        let rows = vec![
            row("README.md", "Modified", true, 2, 1),
            row("sub/aafc/rg/aks/main.tf", "Modified", false, 5, 2),
            row("sub/aafc/rg/ingress/traefik.tf", "Added", true, 10, 0),
            row("sub/aafc/rg/ingress/nested/deep.tf", "Deleted", false, 0, 4),
        ];
        let root = TeamyGitFolderNode::build_root(&rows, TeamyGitFolderSort::default());
        assert_eq!(root.files.len(), 1);
        assert_eq!(root.subfolders.len(), 1);
        let top = &root.subfolders[0];
        assert_eq!(top.label, "sub/aafc/rg");
        assert_eq!(top.full_path, "sub/aafc/rg");
        assert_eq!(top.depth, 0);
        assert_eq!(top.file_count, 3);
        assert_eq!(top.reviewed_count, 1);
        assert_eq!(top.added_lines, 15);
        assert_eq!(top.removed_lines, 6);
        assert_eq!(top.subfolders.len(), 2);
        assert_eq!(top.subfolders[0].label, "aks");
        assert_eq!(top.subfolders[1].label, "ingress");
        assert_eq!(top.subfolders[1].subfolders[0].label, "nested");
        assert_eq!(top.subfolders[1].subfolders[0].depth, 2);

        let mut expanded = HashSet::new();
        assert_eq!(root.deepest_expanded_layer(&expanded), None);
        assert_eq!(root.expand_one_layer(&mut expanded), Some(0));
        assert!(expanded.contains("sub/aafc/rg"));
        assert!(!expanded.contains("sub/aafc/rg/ingress"));

        assert_eq!(root.expand_one_layer(&mut expanded), Some(1));
        assert!(expanded.contains("sub/aafc/rg/aks"));
        assert!(expanded.contains("sub/aafc/rg/ingress"));
        assert!(!expanded.contains("sub/aafc/rg/ingress/nested"));

        assert_eq!(root.expand_one_layer(&mut expanded), Some(2));
        assert!(expanded.contains("sub/aafc/rg/ingress/nested"));
        assert_eq!(root.expand_one_layer(&mut expanded), None);

        assert_eq!(root.collapse_one_layer(&mut expanded), Some(2));
        assert!(!expanded.contains("sub/aafc/rg/ingress/nested"));
        assert!(expanded.contains("sub/aafc/rg/ingress"));

        assert_eq!(root.collapse_one_layer(&mut expanded), Some(1));
        assert!(!expanded.contains("sub/aafc/rg/ingress"));
        assert!(expanded.contains("sub/aafc/rg"));

        assert_eq!(root.collapse_one_layer(&mut expanded), Some(0));
        assert!(expanded.is_empty());
        assert_eq!(root.collapse_one_layer(&mut expanded), None);
    }
}
