use crate::domain::CodeChanges;
use crate::domain::MethodEvidence;
use crate::domain::MethodKey;
use crate::domain::MethodKind;
use crate::domain::SessionId;
use facet::Facet;

/// Evidence within one original base/head pair. The enclosing group
/// carries the shared name and descriptor once.
#[derive(Clone, Debug, Facet, PartialEq, Eq)]
pub struct ComparedMethodChange {
    pub session_id: SessionId,
    pub kind: MethodKind,
    pub base_code_bytes: Option<usize>,
    pub head_code_bytes: Option<usize>,
    pub code_changes: CodeChanges,
    pub declaration_changed: bool,
    pub proven_line_cells: usize,
}

impl ComparedMethodChange {
    pub(super) fn split(session_id: SessionId, method: MethodEvidence) -> (MethodKey, Self) {
        (
            MethodKey {
                name: method.name,
                descriptor: method.descriptor,
            },
            Self {
                session_id,
                kind: method.kind,
                base_code_bytes: method.base_code_bytes,
                head_code_bytes: method.head_code_bytes,
                code_changes: method.code_changes,
                declaration_changed: method.declaration_changed,
                proven_line_cells: method.proven_line_cells,
            },
        )
    }
}
