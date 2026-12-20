use super::VariantSource;
use crate::domain::DiffSide;
use crate::domain::EolMode;
use crate::domain::JarChange;
use crate::domain::JarKind;
use crate::domain::RepoRelativePath;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct VariantSummary {
    pub path: RepoRelativePath,
    pub side: DiffSide,
    pub left: VariantSource,
    pub right: VariantSource,
    pub added_line_count: usize,
    pub deleted_line_count: usize,
    pub change_count: usize,
    #[facet(default)]
    pub eol: EolMode,
    #[facet(default)]
    pub aligned_crlf_lines: usize,
    /// Classification of the left and right payloads, independent of the
    /// selected method, rendered text or listing limits.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub jar: Option<JarChange>,
}

impl VariantSummary {
    /// Equal bytes can still come from different paths or different file modes.
    #[must_use]
    pub fn same_entry(&self) -> bool {
        self.jar
            .as_ref()
            .is_none_or(|j| j.kind == JarKind::Unchanged)
            && self.change_count == 0
            && self.aligned_crlf_lines == 0
            && self.left.path == self.right.path
            && self.left.mode == self.right.mode
    }
}
