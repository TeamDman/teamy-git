use super::ClassSelection;
use facet::Facet;
use teamy_git_jar::ClassInfo;
use teamy_git_jar::MethodEvidence;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct ClassDisplay {
    pub selection: ClassSelection,
    pub base: Option<ClassInfo>,
    pub head: Option<ClassInfo>,
    pub methods: Vec<MethodEvidence>,
    pub truncated: bool,
}
