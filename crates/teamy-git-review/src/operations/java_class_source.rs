use super::FilesDiffOperation;
use super::OperationError;
use super::java_method_map::JavaMethodMap;
use crate::document::ReviewDocument;
use crate::domain::BlobId;
use crate::domain::ChangedFile;
use crate::domain::ClassDisplay;
use crate::domain::ClassInfo;
use crate::domain::ClassSelection;
use crate::domain::ClassView;
use crate::domain::JavaMethodRange;
use crate::domain::JavaSourceStatus;
use crate::domain::MethodEvidence;
use crate::domain::MethodKey;
use crate::domain::MethodKind;
use crate::domain::RepoRelativePath;
use crate::git_review::GitReviewReader;
use crate::store::SessionStore;
use eyre::Result;
use eyre::ensure;
use eyre::eyre;
use teamy_cancellation::CancellationScope;
use teamy_git_jar::ClassEvidence;
use teamy_git_jar::class_evidence;
use teamy_git_vineflower::ClassInput;
use teamy_git_vineflower::Provider;
use teamy_git_vineflower::VineflowerProvenance;

/// The live window may retain this for the selected class only. Switching
/// methods should never launch a new JVM or re-open the user's JARs.
#[derive(Debug)]
pub struct JavaClassSource {
    file: ChangedFile,
    evidence: ClassEvidence,
    base: Option<JavaMethodMap>,
    head: Option<JavaMethodMap>,
    provenance: VineflowerProvenance,
    ranges: Vec<JavaMethodRange>,
}

impl JavaClassSource {
    /// Load the already pinned blobs. Validate the evidence request before
    /// consulting the provider, including on the first call from the CLI.
    /// # Errors
    /// Rejects non-classes, unparseable inputs, invalid selections and provider errors.
    pub fn load(
        store: &SessionStore,
        reader: &GitReviewReader,
        file: ChangedFile,
        selection: &ClassSelection,
        cancel: &CancellationScope,
    ) -> Result<Self> {
        cancel.bail_if_cancelled()?;
        ensure!(
            reader.is_class(&file.path),
            "Choose a changed .class entry in a JAR review."
        );
        let read =
            |id: &Option<BlobId>| id.as_ref().map(|id| reader.read_blob_bytes(id)).transpose();
        let before = read(&file.base_blob_id)?;
        let after = read(&file.head_blob_id)?;
        let evidence = class_evidence(before.as_deref(), after.as_deref());
        validate(&evidence, selection)?;
        let left = input(evidence.base.as_ref(), before.as_deref())?;
        let right = input(evidence.head.as_ref(), after.as_deref())?;
        let pair = Provider::from_env()?.decompile(store.app_home(), left, right, cancel)?;
        cancel.bail_if_cancelled()?;
        let base = pair.base.map(JavaMethodMap::new);
        let head = pair.head.map(JavaMethodMap::new);
        let ranges = evidence
            .methods
            .iter()
            .filter_map(|method| range_for(method, base.as_ref(), head.as_ref()))
            .collect();
        cancel.bail_if_cancelled()?;
        Ok(Self {
            file,
            evidence,
            base,
            head,
            provenance: pair.provenance,
            ranges,
        })
    }

    #[must_use]
    pub fn matches(&self, file: &ChangedFile) -> bool {
        self.file.path == file.path
            && self.file.base_blob_id == file.base_blob_id
            && self.file.head_blob_id == file.head_blob_id
    }

    /// # Errors
    /// Returns selection or generated diff errors. Raw evidence always
    /// describes the source class files, including for identical Java.
    pub fn document(
        &self,
        selection: &ClassSelection,
        syntax: bool,
    ) -> Result<ReviewDocument, OperationError> {
        validate(&self.evidence, selection).map_err(OperationError::invalid)?;
        let focus = selection
            .method
            .as_ref()
            .and_then(|key| self.ranges.iter().find(|r| &r.method == key));
        let (base, head) = if let Some(range) = focus {
            (
                self.base.as_ref().and_then(|a| a.slice(range.base?)),
                self.head.as_ref().and_then(|b| b.slice(range.head?)),
            )
        } else {
            (
                self.base.as_ref().map(|a| a.text.as_str()),
                self.head.as_ref().map(|b| b.text.as_str()),
            )
        };
        let mut doc = FilesDiffOperation::generated_document(
            self.file.clone(),
            self.evidence.head.as_ref().map_or(0, |info| info.bytes),
            self.evidence.summary.clone(),
            base.unwrap_or_default(),
            head.unwrap_or_default(),
        )?;
        if syntax && let Some(diff) = &mut doc.source_diff {
            let path =
                RepoRelativePath::parse("generated.java").map_err(OperationError::invalid)?;
            diff.highlight(&path, base, head);
        }
        let fallback = (selection.method.is_some() && focus.is_none())
            .then(|| "No exact declaration mapping. Showing the whole class.".to_owned());
        doc.class = Some(Box::new(ClassDisplay {
            selection: selection.clone(),
            base: self.evidence.base.clone(),
            head: self.evidence.head.clone(),
            methods: self.evidence.methods.clone(),
            truncated: false,
            java_methods: self.ranges.clone(),
            source: Some(Box::new(JavaSourceStatus {
                provenance: self.provenance.clone(),
                mapped_methods: self.ranges.len(),
                method_focused: focus.is_some(),
                identical_text: base == head,
                syntax_errors: self
                    .base
                    .iter()
                    .chain(self.head.iter())
                    .any(|side| side.syntax_errors),
                fallback,
            })),
        }));
        Ok(doc)
    }
}

fn validate(evidence: &ClassEvidence, selection: &ClassSelection) -> Result<()> {
    selection.validate()?;
    ensure!(
        selection.view == ClassView::Source,
        "Choose the Java source view."
    );
    if let Some(key) = &selection.method {
        ensure!(
            evidence
                .methods
                .iter()
                .any(|m| m.name == key.name && m.descriptor == key.descriptor),
            "No changed method with this name and descriptor"
        );
    }
    Ok(())
}

fn input<'a>(
    info: Option<&'a ClassInfo>,
    bytes: Option<&'a [u8]>,
) -> Result<Option<ClassInput<'a>>> {
    let Some(bytes) = bytes else { return Ok(None) };
    let info =
        info.ok_or_else(|| eyre!("The JVM class could not be parsed. Inspect its raw bytes."))?;
    Ok(Some(ClassInput {
        name: &info.name,
        bytes,
    }))
}

fn range_for(
    method: &MethodEvidence,
    base: Option<&JavaMethodMap>,
    head: Option<&JavaMethodMap>,
) -> Option<JavaMethodRange> {
    let key = MethodKey {
        name: method.name.clone(),
        descriptor: method.descriptor.clone(),
    };
    let base = base.and_then(|java| java.method(&key));
    let head = head.and_then(|java| java.method(&key));
    if base.is_some() != (method.kind != MethodKind::Added)
        || head.is_some() != (method.kind != MethodKind::Removed)
    {
        return None;
    }
    Some(JavaMethodRange {
        method: key,
        base,
        head,
    })
}
