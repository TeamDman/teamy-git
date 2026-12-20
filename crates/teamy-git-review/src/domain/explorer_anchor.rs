use super::RepoRelativePath;
use facet::Facet;

/// Preferred top row. A file and folder can share a path after a type change.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(deny_unknown_fields)]
pub struct ExplorerAnchor {
    pub path: RepoRelativePath,
    pub folder: bool,
}

impl ExplorerAnchor {
    #[must_use]
    pub fn matches(&self, path: &RepoRelativePath, folder: bool) -> bool {
        self.folder == folder && self.path == *path
    }
}

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ExplorerScroll {
    Rows(i32),
    To(ExplorerAnchor),
}

impl ExplorerScroll {
    /// Resolve against the actual row sequence. Relative movement saturates
    /// at its endpoints. Absolute paths must be present in this layout.
    pub fn resolve<'a>(
        &self,
        rows: impl IntoIterator<Item = (&'a RepoRelativePath, bool)>,
        from: Option<&ExplorerAnchor>,
    ) -> Option<ExplorerAnchor> {
        let mut rows = rows.into_iter();
        match self {
            Self::To(target) => rows
                .any(|(path, folder)| target.matches(path, folder))
                .then(|| target.clone()),
            Self::Rows(0) => None,
            Self::Rows(delta) => {
                let rows = rows.collect::<Vec<_>>();
                let start = from
                    .and_then(|anchor| {
                        rows.iter()
                            .position(|&(path, folder)| anchor.matches(path, folder))
                    })
                    .unwrap_or(0);
                let offset = isize::try_from(*delta).ok()?;
                let index = start
                    .saturating_add_signed(offset)
                    .min(rows.len().checked_sub(1)?);
                let (path, folder) = rows[index];
                Some(ExplorerAnchor {
                    path: path.clone(),
                    folder,
                })
            }
        }
    }
}
