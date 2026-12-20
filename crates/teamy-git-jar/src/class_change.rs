use super::class_file::ClassFile;
use super::class_file::Member;
use super::class_file::Method;
use super::line_proof;
use super::references::References;
use crate::JarChange;
use crate::JarKind;
use crate::PoolIndexChanges;
use facet::Facet;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum MethodKind {
    Added,
    Removed,
    Bytecode,
    Signature,
    LineNumbersOnly,
    ReferencedConstant,
    Unclassified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum CatchChange {
    /// Same ranges, targets and caught classes in the same order.
    Reindexed,
    /// At least one aligned handler catches a different type.
    DifferentType,
    /// Changed handler count, protected range or handler location.
    Layout,
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct CodeChanges {
    pub instructions: bool,
    pub exception_table: bool,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub catch_change: Option<CatchChange>,
    pub referenced_constant: bool,
    /// First instruction with an unchanged index referencing a changed
    /// pool entry when the instruction stream is byte-identical.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub first_constant_pc: Option<usize>,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub pool_indices_only: Option<PoolIndexChanges>,
}

impl CodeChanges {
    #[must_use]
    pub fn reference_pc(&self) -> Option<usize> {
        self.pool_indices_only
            .as_ref()
            .and_then(|p| p.first_changed_symbol_pc)
            .or(self.first_constant_pc)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct MethodEvidence {
    pub name: String,
    pub descriptor: String,
    pub kind: MethodKind,
    pub base_code_bytes: Option<usize>,
    pub head_code_bytes: Option<usize>,
    pub code_changes: CodeChanges,
    pub declaration_changed: bool,
    pub proven_line_cells: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct ClassInfo {
    pub name: String,
    pub major: u16,
    pub minor: u16,
    pub bytes: usize,
    pub fields: usize,
    pub methods: usize,
}

impl From<&ClassFile<'_>> for ClassInfo {
    fn from(class: &ClassFile) -> Self {
        Self {
            name: class.class.name.clone(),
            major: class.major,
            minor: class.minor,
            bytes: class.bytes.len(),
            fields: class.fields.len(),
            methods: class.methods.len(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct ClassEvidence {
    pub summary: JarChange,
    pub base: Option<ClassInfo>,
    pub head: Option<ClassInfo>,
    /// Changed methods only, sorted by the JVM name and descriptor.
    pub methods: Vec<MethodEvidence>,
}

/// Inspect both raw class files. Byte equality needs no parser. Unsupported
/// differences remain unclassified, including malformed line tables.
#[must_use]
pub fn class_evidence(base: Option<&[u8]>, head: Option<&[u8]>) -> ClassEvidence {
    Pair::parse(base, head).evidence()
}

#[derive(Debug)]
pub(super) struct Pair<'a> {
    pub base: Option<ClassFile<'a>>,
    pub head: Option<ClassFile<'a>>,
    pub issue: Option<String>,
    identical: bool,
}

impl<'a> Pair<'a> {
    pub fn parse(base: Option<&'a [u8]>, head: Option<&'a [u8]>) -> Self {
        let identical = base == head;
        let mut issues = Vec::new();
        let mut parse = |label: &str, bytes: &'a [u8]| match ClassFile::parse(bytes) {
            Ok(file) => Some(file),
            Err(error) => {
                issues.push(format!("{label} class: {error}"));
                None
            }
        };
        let base = base.and_then(|bytes| parse("Base", bytes));
        let head = head.and_then(|bytes| parse("Head", bytes));
        Self {
            base,
            head,
            identical,
            issue: (!issues.is_empty()).then(|| issues.join(" · ")),
        }
    }

    pub fn evidence(&self) -> ClassEvidence {
        let mut report = ClassEvidence {
            summary: JarChange::simple(JarKind::Unclassified),
            base: self.base.as_ref().map(ClassInfo::from),
            head: self.head.as_ref().map(ClassInfo::from),
            methods: Vec::new(),
        };
        if self.identical {
            report.summary.kind = JarKind::Unchanged;
        }
        report.summary.reason.clone_from(&self.issue);
        if self.identical || self.issue.is_some() {
            return report;
        }
        let mut summary = JarChange::simple(JarKind::Unclassified);
        let mut references = None;
        match (&self.base, &self.head) {
            (None, None) => summary.kind = JarKind::Unchanged,
            (None, Some(_)) => summary.kind = JarKind::ClassAdded,
            (Some(_), None) => summary.kind = JarKind::ClassRemoved,
            (Some(a), Some(b)) => {
                summary.signature_changed = a.class != b.class || a.fields != b.fields;
                match line_proof::prove(a, b) {
                    Ok(cells) => {
                        summary.kind = JarKind::LineNumbersOnly;
                        summary.proven_line_cells = cells;
                    }
                    Err(reason) => {
                        summary.reason = Some(reason.into());
                        references = Some(References::compare(&a.pool, &b.pool));
                    }
                }
            }
        }
        if summary.kind != JarKind::Unchanged {
            report.methods = self.methods(
                references.as_ref(),
                summary.kind == JarKind::LineNumbersOnly,
            );
        }
        summary.changed_methods = report.methods.len();
        summary.bytecode_methods = report
            .methods
            .iter()
            .filter(|method| method.kind == MethodKind::Bytecode)
            .count();
        summary.referenced_constant_methods = report
            .methods
            .iter()
            .filter(|method| method.code_changes.referenced_constant)
            .count();
        summary.signature_changed |= report.methods.iter().any(|m| m.declaration_changed);
        if summary.kind == JarKind::Unclassified {
            if summary.bytecode_methods > 0 {
                summary.kind = JarKind::Bytecode;
            } else if summary.signature_changed {
                summary.kind = JarKind::Signature;
            }
        }
        if summary.kind != JarKind::Unclassified {
            summary.reason = None;
        }
        report.summary = summary;
        report
    }

    fn methods(&self, references: Option<&References<'_>>, proven: bool) -> Vec<MethodEvidence> {
        let names: BTreeSet<_> = self
            .base
            .iter()
            .chain(self.head.iter())
            .flat_map(|c| c.methods.keys())
            .collect();
        names
            .into_iter()
            .filter_map(|key| {
                let before = self.base.as_ref().and_then(|file| file.methods.get(key));
                let after = self.head.as_ref().and_then(|file| file.methods.get(key));
                MethodEvidence::compare(key, before, after, references, proven)
            })
            .collect()
    }
}

impl MethodEvidence {
    fn compare(
        key: &Member,
        base: Option<&Method>,
        head: Option<&Method>,
        references: Option<&References<'_>>,
        proven: bool,
    ) -> Option<Self> {
        let before = base.and_then(|m| m.code.as_ref());
        let after = head.and_then(|m| m.code.as_ref());
        let instructions_changed = before
            .zip(after)
            .is_some_and(|(a, b)| a.instructions != b.instructions);
        let exception_table_changed = before
            .zip(after)
            .is_some_and(|(a, b)| a.handlers != b.handlers);
        let declaration_changed = base.map(|m| &m.declaration) != head.map(|m| &m.declaration);
        let catch_change = references
            .zip(before.zip(after))
            .and_then(|(refs, (a, b))| refs.catches(a, b));
        let first_constant_pc = match (references, before, after) {
            (Some(refs), Some(code), Some(_)) if !instructions_changed => refs.first_use(code),
            _ => None,
        };
        let referenced_constant_changed = (!exception_table_changed
            && catch_change == Some(CatchChange::DifferentType))
            || first_constant_pc.is_some();
        if base.map(|m| m.raw) == head.map(|m| m.raw)
            && !referenced_constant_changed
            && !declaration_changed
        {
            return None;
        }
        let pool_indices_only = match (references, before, after) {
            (Some(refs), Some(a), Some(b)) if instructions_changed => {
                refs.pool.indices_only(a.instructions, b.instructions)
            }
            _ => None,
        };
        let mut proven_line_cells = 0;
        let kind = match (base, head) {
            (None, _) => MethodKind::Added,
            (_, None) => MethodKind::Removed,
            (Some(a), Some(b)) if proven => {
                proven_line_cells = line_proof::lines(a)
                    .iter()
                    .zip(line_proof::lines(b))
                    .filter(|(x, y)| x.number != y.number)
                    .count();
                MethodKind::LineNumbersOnly
            }
            _ if instructions_changed || exception_table_changed => MethodKind::Bytecode,
            _ if declaration_changed => MethodKind::Signature,
            _ if referenced_constant_changed => MethodKind::ReferencedConstant,
            _ => MethodKind::Unclassified,
        };
        Some(Self {
            name: key.name.clone(),
            descriptor: key.descriptor.clone(),
            kind,
            base_code_bytes: before.map(|code| code.instructions.len()),
            head_code_bytes: after.map(|code| code.instructions.len()),
            code_changes: CodeChanges {
                instructions: instructions_changed,
                exception_table: exception_table_changed,
                catch_change,
                referenced_constant: referenced_constant_changed,
                first_constant_pc,
                pool_indices_only,
            },
            declaration_changed,
            proven_line_cells,
        })
    }
}
