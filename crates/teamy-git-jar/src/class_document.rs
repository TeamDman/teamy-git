use super::class_change::Pair;
use super::listing::Listing;
use super::listing::hex;
use crate::ClassEvidence;
use crate::JarKind;
use eyre::Result;
use eyre::ensure;
use facet::Facet;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct ClassDocument {
    pub evidence: ClassEvidence,
    pub base: Option<String>,
    pub head: Option<String>,
    pub truncated: bool,
    /// One-based line in the selected method listing, never a blob offset.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub reference_head_line: Option<usize>,
}

/// Align the changed methods by descriptor. The instruction bytes are
/// always printed, even when a symbolic annotation is available. A class
/// the reader cannot interpret still gets a raw difference listing.
///
/// # Errors
/// Rejects unknown method selections or an inconsistent parsed class.
pub fn bytecode_diff(
    base: Option<&[u8]>,
    head: Option<&[u8]>,
    method: Option<(&str, &str)>,
) -> Result<ClassDocument> {
    ClassComparison::new(base, head).bytecode(method)
}

/// Parsed sides and the change classification. Filtering before formatting
/// avoids building a full disassembly for every rejected class.
#[derive(Debug)]
pub struct ClassComparison<'a> {
    base: Option<&'a [u8]>,
    head: Option<&'a [u8]>,
    pair: Pair<'a>,
    evidence: ClassEvidence,
}

impl<'a> ClassComparison<'a> {
    #[must_use]
    pub fn new(base: Option<&'a [u8]>, head: Option<&'a [u8]>) -> Self {
        let pair = Pair::parse(base, head);
        let evidence = pair.evidence();
        Self {
            base,
            head,
            pair,
            evidence,
        }
    }

    #[must_use]
    pub fn evidence(&self) -> &ClassEvidence {
        &self.evidence
    }

    /// Render a listing using the already parsed classes.
    /// # Errors
    /// Rejects unknown methods or an inconsistent class.
    pub fn bytecode(self, method: Option<(&str, &str)>) -> Result<ClassDocument> {
        let Self {
            base,
            head,
            pair,
            evidence,
        } = self;
        if let Some((name, descriptor)) = method {
            ensure!(
                evidence
                    .methods
                    .iter()
                    .any(|m| m.name == name && m.descriptor == descriptor),
                "No changed method with this name and descriptor"
            );
        }
        let mut left = Listing::default();
        let mut right = Listing::default();
        if pair.issue.is_none() {
            if let Some(a) = &pair.base {
                left = Listing::render(a, pair.head.as_ref(), &evidence, method)?;
            }
            if let Some(b) = &pair.head {
                right = Listing::render(b, pair.base.as_ref(), &evidence, method)?;
            }
        }
        if pair.issue.is_some()
            || (evidence.summary.kind == JarKind::Unclassified && left.text == right.text)
        {
            raw_rows(&mut left, &mut right, base, head);
        }
        Ok(document(evidence, base, head, left, right))
    }
}

/// Compare the original class payloads in differing 16-byte blocks.
#[must_use]
pub fn raw_class_diff(base: Option<&[u8]>, head: Option<&[u8]>) -> ClassDocument {
    let mut left = Listing::default();
    let mut right = Listing::default();
    raw_rows(&mut left, &mut right, base, head);
    document(Pair::parse(base, head).evidence(), base, head, left, right)
}

fn document(
    evidence: ClassEvidence,
    base: Option<&[u8]>,
    head: Option<&[u8]>,
    left: Listing,
    right: Listing,
) -> ClassDocument {
    ClassDocument {
        evidence,
        base: base.map(|_| left.text),
        head: head.map(|_| right.text),
        truncated: left.truncated || right.truncated,
        reference_head_line: right.reference_line,
    }
}

fn raw_rows(left: &mut Listing, right: &mut Listing, base: Option<&[u8]>, head: Option<&[u8]>) {
    let a = base.unwrap_or_default();
    let b = head.unwrap_or_default();
    left.line(format_args!("Changed class bytes  ·  {} bytes", a.len()));
    right.line(format_args!("Changed class bytes  ·  {} bytes", b.len()));
    for i in (0..a.len().max(b.len())).step_by(16) {
        if left.truncated && right.truncated {
            break;
        }
        let x = a.get(i..(i + 16).min(a.len())).unwrap_or_default();
        let y = b.get(i..(i + 16).min(b.len())).unwrap_or_default();
        if x == y {
            continue;
        }
        for (out, data) in [(&mut *left, x), (&mut *right, y)] {
            if !out.truncated && !data.is_empty() {
                out.line(format_args!("{i:08x}  {}", hex(data)));
            }
        }
    }
}
