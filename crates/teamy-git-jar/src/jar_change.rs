use crate::EntryChange;
use crate::class_change::class_evidence;
use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum JarKind {
    /// ZIP layout, timestamps, comments, directory records or compression.
    ArchiveMetadata,
    /// A changed resource, including manifests and embedded archives.
    Resource,
    ClassAdded,
    ClassRemoved,
    /// Every different byte lies in a validated `line_number` value.
    LineNumbersOnly,
    /// At least one matched method has a different instruction stream or exception table.
    Bytecode,
    /// Known change in class, field or method declaration or membership.
    Signature,
    /// A real difference without a stronger classification.
    Unclassified,
    /// Byte-identical entries do not normally appear in a changed file list.
    Unchanged,
}

impl JarKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ArchiveMetadata => "ZIP metadata",
            Self::Resource => "Resource",
            Self::ClassAdded => "New class",
            Self::ClassRemoved => "Removed class",
            Self::LineNumbersOnly => "Line numbers only",
            Self::Bytecode => "Bytecode",
            Self::Signature => "Signature",
            Self::Unclassified => "Unclassified",
            Self::Unchanged => "Unchanged",
        }
    }

    #[must_use]
    pub const fn is_class(self) -> bool {
        !matches!(
            self,
            Self::ArchiveMetadata | Self::Resource | Self::Unchanged
        )
    }
}

/// Primary categories are exclusive. The independent fields preserve mixed
/// evidence (e.g. a changed method body and a new method in the same class).
#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct JarChange {
    pub kind: JarKind,
    pub changed_methods: usize,
    pub bytecode_methods: usize,
    /// Methods with identical instruction bytes that use a changed pool entry.
    /// The entry or one of its indices can differ without changing behavior.
    #[facet(default)]
    pub referenced_constant_methods: usize,
    pub signature_changed: bool,
    pub proven_line_cells: usize,
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub reason: Option<String>,
}

impl JarChange {
    pub(super) fn simple(kind: JarKind) -> Self {
        Self {
            kind,
            changed_methods: 0,
            bytecode_methods: 0,
            referenced_constant_methods: 0,
            signature_changed: false,
            proven_line_cells: 0,
            reason: None,
        }
    }

    /// Only class entries opt in to class parsing. Invalid ones remain
    /// reviewable as exact binary payloads with an explicit reason.
    #[must_use]
    pub fn classify(change: &EntryChange) -> Self {
        if change.metadata {
            Self::simple(JarKind::ArchiveMetadata)
        } else if change.base == change.head {
            Self::simple(JarKind::Unchanged)
        } else if change.path.strip_suffix(".class").is_some() {
            class_evidence(change.base, change.head).summary
        } else {
            Self::simple(JarKind::Resource)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Facet)]
pub struct JarCounts {
    pub archive_metadata: usize,
    pub resources: usize,
    pub added_classes: usize,
    pub removed_classes: usize,
    pub line_numbers_only: usize,
    pub bytecode: usize,
    pub signature: usize,
    pub unclassified: usize,
}

impl JarCounts {
    pub fn record(&mut self, kind: JarKind) {
        let counter = match kind {
            JarKind::ArchiveMetadata => &mut self.archive_metadata,
            JarKind::Resource => &mut self.resources,
            JarKind::ClassAdded => &mut self.added_classes,
            JarKind::ClassRemoved => &mut self.removed_classes,
            JarKind::LineNumbersOnly => &mut self.line_numbers_only,
            JarKind::Bytecode => &mut self.bytecode,
            JarKind::Signature => &mut self.signature,
            JarKind::Unclassified => &mut self.unclassified,
            JarKind::Unchanged => return,
        };
        *counter += 1;
    }

    #[must_use]
    pub const fn count(&self, kind: JarKind) -> usize {
        match kind {
            JarKind::ArchiveMetadata => self.archive_metadata,
            JarKind::Resource => self.resources,
            JarKind::ClassAdded => self.added_classes,
            JarKind::ClassRemoved => self.removed_classes,
            JarKind::LineNumbersOnly => self.line_numbers_only,
            JarKind::Bytecode => self.bytecode,
            JarKind::Signature => self.signature,
            JarKind::Unclassified => self.unclassified,
            JarKind::Unchanged => 0,
        }
    }

    #[must_use]
    pub fn total(&self) -> usize {
        self.archive_metadata
            .saturating_add(self.resources)
            .saturating_add(self.added_classes)
            .saturating_add(self.removed_classes)
            .saturating_add(self.line_numbers_only)
            .saturating_add(self.bytecode)
            .saturating_add(self.signature)
            .saturating_add(self.unclassified)
    }
}

impl FromIterator<JarKind> for JarCounts {
    fn from_iter<T: IntoIterator<Item = JarKind>>(iter: T) -> Self {
        let mut counts = Self::default();
        for kind in iter {
            counts.record(kind);
        }
        counts
    }
}
