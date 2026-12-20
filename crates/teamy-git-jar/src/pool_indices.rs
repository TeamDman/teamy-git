//! Compare references by their exact pool structure, even across a reorder.
//! All input code and pool edges have already been checked. A byte difference
//! outside an operand's index rules out this narrower description.
use super::constant_pool::Constant;
use super::constant_pool::Pool;
use super::instructions::instructions;
use super::references::dependency_level;
use facet::Facet;
use std::cell::OnceCell;
use std::collections::HashMap;

/// Counts of instruction operands, including repeated uses of a single slot.
/// Only present when all byte changes in the instruction array are in indices.
/// Other parts of Code and the enclosing class may still differ.
#[derive(Clone, Debug, PartialEq, Eq, Facet, Default)]
pub struct PoolIndexChanges {
    pub references: usize,
    pub changed_indices: usize,
    pub changed_symbols: usize,
    /// First instruction that resolves to a different known symbol. Ignore
    /// unresolved bootstrap references and equivalent reindexed operands.
    #[facet(default,skip_serializing_if=Option::is_none)]
    pub first_changed_symbol_pc: Option<usize>,
    pub unresolved_bootstraps: usize,
}

impl PoolIndexChanges {
    /// Every operand resolves to the same symbolic value in the two pools.
    /// This makes no claim about resolution at runtime.
    #[must_use]
    pub fn same_symbols(&self) -> bool {
        self.changed_symbols == 0 && self.unresolved_bootstraps == 0
    }
}

#[derive(Debug)]
pub(super) struct PoolComparison<'a> {
    base: &'a Pool<'a>,
    head: &'a Pool<'a>,
    ids: OnceCell<(Vec<usize>, Vec<usize>)>,
}

impl<'a> PoolComparison<'a> {
    pub fn new(base: &'a Pool<'a>, head: &'a Pool<'a>) -> Self {
        Self {
            base,
            head,
            ids: OnceCell::new(),
        }
    }

    fn symbols(&self) -> &(Vec<usize>, Vec<usize>) {
        self.ids.get_or_init(|| {
            let mut symbols = HashMap::new();
            (
                intern(self.base, &mut symbols),
                intern(self.head, &mut symbols),
            )
        })
    }

    /// Nonzero catch slots were validated as Class when reading Code.
    pub fn same_catch(&self, base: u16, head: u16) -> bool {
        if base == 0 || head == 0 {
            return base == head;
        }
        let (left, right) = self.symbols();
        left[usize::from(base)] == right[usize::from(head)]
    }

    pub fn indices_only(&self, base: &[u8], head: &[u8]) -> Option<PoolIndexChanges> {
        if base.len() != head.len() {
            return None;
        }
        // Reject changed opcodes, immediates, switch tables, branch offsets,
        // invokeinterface counts and multianewarray dimensions before interning.
        let mut proof = PoolIndexChanges::default();
        for (a, b) in instructions(base).zip(instructions(head)) {
            let (a, b) = (a.ok()?, b.ok()?);
            if a.pc != b.pc || a.bytes[0] != b.bytes[0] {
                return None;
            }
            if a.bytes != b.bytes {
                a.reference()?;
                let end = if a.bytes[0] == 0x12 { 2 } else { 3 };
                if a.bytes[end..] != b.bytes[end..] {
                    return None;
                }
                proof.changed_indices += 1;
            }
        }
        if proof.changed_indices == 0 {
            return None;
        }
        // Include unchanged indices: the referenced value can change in place.
        let (left, right) = self.symbols();
        for (a, b) in instructions(base).zip(instructions(head)) {
            let (a, b) = (a.ok()?, b.ok()?);
            if let Some((before, _)) = a.reference() {
                let (after, _) = b.reference()?;
                let (l, r) = (
                    *left.get(usize::from(before))?,
                    *right.get(usize::from(after))?,
                );
                proof.references += 1;
                if l == 0 || r == 0 {
                    proof.unresolved_bootstraps += 1;
                } else if l != r {
                    proof.changed_symbols += 1;
                    proof.first_changed_symbol_pc.get_or_insert(a.pc);
                }
            }
        }
        Some(proof)
    }
}

// Intern leaves exactly once per slot. Byte strings can be long and reused
// thousands of times. Comparing expanded strings per use would amplify work.
// Equality includes the tag and all bytes, including raw float and UTF-8 bits.
#[derive(Debug, Eq, Hash, PartialEq)]
enum Symbol<'a> {
    Leaf(u8, &'a [u8]),
    Link(u8, usize, usize),
}

fn intern<'a>(pool: &Pool<'a>, symbols: &mut HashMap<Symbol<'a>, usize>) -> Vec<usize> {
    let mut ids = vec![0; pool.all().len()];
    for level in 0..=3 {
        for (slot, entry) in pool.all().iter().enumerate() {
            if dependency_level(entry) != level {
                continue;
            }
            let Some(value) = symbol(entry, &ids) else {
                continue;
            };
            let next = symbols.len() + 1;
            ids[slot] = *symbols.entry(value).or_insert(next);
        }
    }
    ids
}

fn symbol<'a>(constant: &Constant<'a>, ids: &[usize]) -> Option<Symbol<'a>> {
    let child = |at| ids[usize::from(constant.index(at))];
    let tag = constant.tag;
    Some(match tag {
        1 | 3..=6 => Symbol::Leaf(tag, constant.bytes),
        7 | 8 | 16 | 19 | 20 => Symbol::Link(tag, child(0), 0),
        9..=12 => Symbol::Link(tag, child(0), child(2)),
        15 => Symbol::Link(tag, usize::from(constant.bytes[0]), child(1)),
        // A bootstrap index reaches outside the validated pool, so leave
        // Dynamic, InvokeDynamic and reserved slots unresolved.
        _ => return None,
    })
}
