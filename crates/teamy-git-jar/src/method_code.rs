//! JVMS §4.7.3 and §4.7.12. Only the two bytes of each `line_number`
//! are candidates for the debug-only proof. `start_pc`, counts, lengths,
//! surrounding attributes and the full Code array remain in the comparison.
use super::class_file::Budget;
use super::class_reader::Reader;
use super::constant_pool::Pool;
use super::instructions::boundaries;
use eyre::Result;
use eyre::ensure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub offset: usize,
    pub pc: u16,
    pub number: u16,
}

#[derive(Debug)]
pub(super) struct Code<'a> {
    pub stack: u16,
    pub locals: u16,
    pub instructions: &'a [u8],
    pub handlers: &'a [u8],
    pub lines: Vec<Line>,
}

impl<'a> Code<'a> {
    pub fn read(mut body: Reader<'a>, pool: &Pool, budget: &mut Budget) -> Result<Self> {
        let stack = body.u2()?;
        let locals = body.u2()?;
        let size = body.u4()?;
        ensure!((1..=65535).contains(&size), "Invalid method length");
        let instructions = body.take(usize::try_from(size)?)?;
        let starts = boundaries(instructions, pool)?;
        let count = usize::from(body.u2()?);
        let handlers = body.take(count * 8)?;
        validate_handlers(handlers, &starts, pool)?;
        let mut lines = Vec::new();
        for _ in 0..body.u2()? {
            let name = pool.utf8(body.u2()?)?;
            let mut attr = body.block()?;
            ensure!(name != "Code", "Nested Code attribute");
            if name != "LineNumberTable" {
                continue;
            }
            let count = usize::from(attr.u2()?);
            ensure!(
                attr.bytes().len() == 4 * count,
                "Malformed LineNumberTable length"
            );
            budget.charge(count * size_of::<Line>())?;
            lines.reserve(count);
            for _ in 0..count {
                let pc = attr.u2()?;
                ensure!(
                    starts.get(usize::from(pc)) == Some(&true),
                    "LineNumberTable start_pc {pc} is not an instruction"
                );
                lines.push(Line {
                    offset: attr.position(),
                    pc,
                    number: attr.u2()?,
                });
            }
            attr.finish()?;
        }
        body.finish()?;
        Ok(Self {
            stack,
            locals,
            instructions,
            handlers,
            lines,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Handler {
    pub start: u16,
    pub end: u16,
    pub target: u16,
    pub catch: u16,
}

// The count in Code has already bounded the table to exactly 8 bytes per row.
pub(super) fn handlers(bytes: &[u8]) -> impl Iterator<Item = Handler> {
    bytes.as_chunks::<8>().0.iter().map(|row| {
        let word = |n: usize| u16::from_be_bytes([row[n], row[n + 1]]);
        Handler {
            start: word(0),
            end: word(2),
            target: word(4),
            catch: word(6),
        }
    })
}

fn validate_handlers(bytes: &[u8], starts: &[bool], pool: &Pool) -> Result<()> {
    let valid = |pc| starts.get(pc) == Some(&true);
    for row in handlers(bytes) {
        let start = usize::from(row.start);
        let end = usize::from(row.end);
        let handler = usize::from(row.target);
        let catch = row.catch;
        ensure!(
            start < end && valid(start) && (end == starts.len() || valid(end)) && valid(handler),
            "Invalid exception handler offset"
        );
        if catch != 0 {
            pool.class(catch)?;
        }
    }
    Ok(())
}
