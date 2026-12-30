use super::teamy_git_changed_file_row::TeamyGitChangedFileRow;
use super::teamy_git_folder_tree_row::TeamyGitFolderTreeRow;
use crate::domain::RepoRelativePath;
use crate::domain::SessionId;
use std::collections::BTreeMap;

/// Recursive folder-tree node with compressed single-child directory chains and rolled-up counts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct TeamyGitFolderNode {
    pub label: String,
    pub full_path: String,
    pub subfolders: Vec<Self>,
    pub files: Vec<TeamyGitChangedFileRow>,
    pub file_count: usize,
    pub reviewed_count: usize,
    pub added_lines: usize,
    pub removed_lines: usize,
}

impl TeamyGitFolderNode {
    /// Build a compressed recursive folder tree with rolled-up counts from changed file rows.
    #[must_use]
    pub(super) fn build_root(rows: &[TeamyGitChangedFileRow]) -> Self {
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
        root.finalize_metrics();
        root
    }

    /// Build compressed folder hierarchy rows ready for
    /// [`cloud_terrastodon_ui_shell::reflected_table::ReflectedTable::show_explorable_tree`].
    #[must_use]
    pub(super) fn flatten_rows(
        session_id: &SessionId,
        rows: &[TeamyGitChangedFileRow],
    ) -> Vec<TeamyGitFolderTreeRow> {
        Self::build_root(rows).to_tree_rows(session_id)
    }

    /// Flatten this compressed tree into parent-linked [`TeamyGitFolderTreeRow`] entries.
    #[must_use]
    pub(super) fn to_tree_rows(&self, session_id: &SessionId) -> Vec<TeamyGitFolderTreeRow> {
        let mut out = Vec::new();
        self.push_children(session_id, None, &mut out);
        out
    }

    fn push_children(
        &self,
        session_id: &SessionId,
        parent_id: Option<&str>,
        out: &mut Vec<TeamyGitFolderTreeRow>,
    ) {
        for folder in &self.subfolders {
            if let Ok(path) = RepoRelativePath::parse(&folder.full_path) {
                out.push(TeamyGitFolderTreeRow::from_folder(
                    session_id, parent_id, folder, path,
                ));
                folder.push_children(session_id, Some(&folder.full_path), out);
            }
        }
        for file in &self.files {
            out.push(TeamyGitFolderTreeRow::from_file(parent_id, file));
        }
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

    fn finalize_metrics(&mut self) {
        let mut file_count = self.files.len();
        let mut reviewed_count = self.files.iter().filter(|row| row.is_reviewed()).count();
        let mut added_lines: usize = self.files.iter().map(|row| row.added_lines).sum();
        let mut removed_lines: usize = self.files.iter().map(|row| row.removed_lines).sum();

        for child in &mut self.subfolders {
            child.finalize_metrics();
            file_count += child.file_count;
            reviewed_count += child.reviewed_count;
            added_lines += child.added_lines;
            removed_lines += child.removed_lines;
        }

        self.file_count = file_count;
        self.reviewed_count = reviewed_count;
        self.added_lines = added_lines;
        self.removed_lines = removed_lines;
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
            subfolders,
            files: self.files,
            file_count: 0,
            reviewed_count: 0,
            added_lines: 0,
            removed_lines: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::teamy_git_diff_stat::TeamyGitDiffStat;
    use super::*;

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
    fn compresses_single_child_chains_rolls_up_metrics_and_flattens_parent_links() {
        let session_id = SessionId::parse("sess-1").unwrap();
        let rows = vec![
            row("README.md", "Modified", true, 2, 1),
            row("sub/aafc/rg/aks/main.tf", "Modified", false, 5, 2),
            row("sub/aafc/rg/ingress/traefik.tf", "Added", true, 10, 0),
            row("sub/aafc/rg/ingress/nested/deep.tf", "Deleted", false, 0, 4),
        ];
        let root = TeamyGitFolderNode::build_root(&rows);
        assert_eq!(root.files.len(), 1);
        assert_eq!(root.subfolders.len(), 1);
        let top = &root.subfolders[0];
        assert_eq!(top.label, "sub/aafc/rg");
        assert_eq!(top.full_path, "sub/aafc/rg");
        assert_eq!(top.file_count, 3);
        assert_eq!(top.reviewed_count, 1);
        assert_eq!(top.added_lines, 15);
        assert_eq!(top.removed_lines, 6);
        assert_eq!(top.subfolders.len(), 2);
        assert_eq!(top.subfolders[0].label, "aks");
        assert_eq!(top.subfolders[1].label, "ingress");
        assert_eq!(top.subfolders[1].subfolders[0].label, "nested");

        let flat = root.to_tree_rows(&session_id);
        let find = |id: &str| {
            flat.iter()
                .find(|entry| entry.id == id)
                .unwrap_or_else(|| panic!("missing row {id:?}"))
        };
        let top_row = find("sub/aafc/rg");
        assert!(top_row.is_folder);
        assert_eq!(top_row.parent_id, None);
        assert_eq!(top_row.label, "sub/aafc/rg");
        assert_eq!(top_row.change, "3 files");
        assert_eq!(top_row.review_state, "1/3 reviewed");
        assert_eq!(top_row.added_lines, 15);
        assert_eq!(top_row.removed_lines, 6);

        let aks_row = find("sub/aafc/rg/aks");
        assert!(aks_row.is_folder);
        assert_eq!(aks_row.parent_id.as_deref(), Some("sub/aafc/rg"));

        let main_file = find("file:sub/aafc/rg/aks/main.tf");
        assert!(!main_file.is_folder);
        assert_eq!(main_file.parent_id.as_deref(), Some("sub/aafc/rg/aks"));
        assert_eq!(main_file.label, "main.tf");

        let root_file = find("file:README.md");
        assert!(!root_file.is_folder);
        assert_eq!(root_file.parent_id, None);
    }
}
