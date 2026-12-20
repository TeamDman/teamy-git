use super::ClassSelection;
use super::JavaMethodRange;
use super::JavaSourceStatus;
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
    /// First changed reference in a focused method, in listing coordinates.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub reference_head_line: Option<usize>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub source: Option<Box<JavaSourceStatus>>,
    #[facet(default,skip_serializing_if=Vec::is_empty)]
    pub java_methods: Vec<JavaMethodRange>,
}
