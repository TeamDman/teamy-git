//! A changed constant can affect an instruction whose raw operands did
//! not change. Track direct links through the pool in dependency order.
//! Bootstrap method bodies and unknown attributes stay unclassified.
use super::class_change::CatchChange;
use super::constant_pool::Constant;
use super::constant_pool::Pool;
use super::instructions::instructions;
use super::method_code::Code;
use super::method_code::handlers;
use super::pool_indices::PoolComparison;

#[derive(Debug)]
pub(super) struct References<'a> {
    pub pool: PoolComparison<'a>,
    different: Vec<bool>,
}

impl<'a> References<'a> {
    pub fn compare(a: &'a Pool<'a>, b: &'a Pool<'a>) -> Self {
        let pool = PoolComparison::new(a, b);
        let mut different: Vec<_> = a
            .all()
            .iter()
            .enumerate()
            .map(|(i, value)| Some(value) != b.all().get(i))
            .collect();
        if !different.iter().any(|d| *d) {
            return Self {
                pool,
                different: Vec::new(),
            };
        }
        // A method handle -> method -> name and type -> UTF8 is the
        // deepest chain. A changed index itself was already counted.
        for level in 1..=3 {
            for (i, constant) in a.all().iter().enumerate() {
                if !different[i] && dependency_level(constant) == level {
                    different[i] = linked(constant, &different);
                }
            }
        }
        Self { pool, different }
    }

    pub fn catches(&self, base: &Code, head: &Code) -> Option<CatchChange> {
        if base.handlers.len() != head.handlers.len() {
            return Some(CatchChange::Layout);
        }
        let mut change = None;
        for (a, b) in handlers(base.handlers).zip(handlers(head.handlers)) {
            if (a.start, a.end, a.target) != (b.start, b.end, b.target) {
                return Some(CatchChange::Layout);
            }
            if a.catch == b.catch
                && !self
                    .different
                    .get(usize::from(a.catch))
                    .copied()
                    .unwrap_or(false)
            {
                continue;
            }
            if !self.pool.same_catch(a.catch, b.catch) {
                change = Some(CatchChange::DifferentType);
            } else if a.catch != b.catch {
                change.get_or_insert(CatchChange::Reindexed);
            }
        }
        change
    }

    /// Unchanged instructions may reference a changed pool entry at the
    /// same slot. A changed link does not prove a different runtime value.
    pub fn first_use(&self, code: &Code) -> Option<usize> {
        if self.different.is_empty() {
            return None;
        }
        instructions(code.instructions).find_map(|op| {
            let op = op.ok()?;
            let (index, _) = op.reference()?;
            self.different[usize::from(index)].then_some(op.pc)
        })
    }
}

pub(super) fn dependency_level(constant: &Constant) -> u8 {
    match constant.tag {
        7 | 8 | 12 | 16 | 19 | 20 => 1,
        9..=11 | 17 | 18 => 2,
        15 => 3,
        _ => 0,
    }
}

fn linked(constant: &Constant, different: &[bool]) -> bool {
    let changed = |at| different[usize::from(constant.index(at))];
    match constant.tag {
        7 | 8 | 16 | 19 | 20 => changed(0),
        9..=12 => changed(0) || changed(2),
        15 => changed(1),
        17 | 18 => changed(2),
        _ => false,
    }
}
