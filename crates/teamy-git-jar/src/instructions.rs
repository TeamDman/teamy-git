//! Decode the instruction stream for evidence, validate branch destinations
//! and give `LineNumberTable` a checked set of legal `start_pc` offsets. This
//! is a structural check, not stack, type or JVM verification.
use super::constant_pool::Pool;
use super::opcodes::MNEMONICS;
use eyre::Result;
use eyre::ensure;
use eyre::eyre;
use std::iter;

#[derive(Debug)]
pub(super) struct Instruction<'a> {
    pub pc: usize,
    pub bytes: &'a [u8],
}

impl<'a> Instruction<'a> {
    fn read(code: &'a [u8], pc: usize) -> Result<Self> {
        let rest = &code[pc..];
        let width = match rest[0] {
            0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 2,
            0x11
            | 0x13
            | 0x14
            | 0x84
            | 0x99..=0xa8
            | 0xb2..=0xb8
            | 0xbb
            | 0xbd
            | 0xc0
            | 0xc1
            | 0xc6
            | 0xc7 => 3,
            0xc5 => 4,
            0xb9 | 0xba | 0xc8 | 0xc9 => 5,
            0xaa | 0xab => switch_width(rest, pc)?,
            0xc4 => match rest.get(1) {
                Some(0x84) => 6,
                Some(0x15..=0x19 | 0x36..=0x3a | 0xa9) => 4,
                _ => {
                    eyre::bail!("Invalid wide instruction at {pc}");
                }
            },
            0xca.. => {
                eyre::bail!("Reserved opcode at {pc}");
            }
            _ => 1,
        };
        let bytes = rest
            .get(..width)
            .ok_or_else(|| eyre!("Truncated instruction at {pc}"))?;
        match bytes[0] {
            0xb9 => ensure!(bytes[3] > 0 && bytes[4] == 0, "Invalid invokeinterface"),
            0xba => ensure!(bytes[3..] == [0, 0], "Invalid invokedynamic"),
            0xbc => ensure!((4..=11).contains(&bytes[1]), "Invalid newarray type"),
            0xc5 => ensure!(bytes[3] > 0, "Invalid multianewarray depth"),
            _ => {}
        }
        Ok(Self { pc, bytes })
    }

    pub fn mnemonic(&self) -> &'static str {
        MNEMONICS[usize::from(self.bytes[0])]
    }

    pub fn reference(&self) -> Option<(u16, &'static [u8])> {
        let tags: &[u8] = match self.bytes[0] {
            0x12 | 0x13 => &[3, 4, 7, 8, 15, 16, 17],
            0x14 => &[5, 6, 17],
            0xb2..=0xb5 => &[9],
            0xb6 => &[10],
            0xb7 | 0xb8 => &[10, 11],
            0xb9 => &[11],
            0xba => &[18],
            0xbb | 0xbd | 0xc0 | 0xc1 | 0xc5 => &[7],
            _ => return None,
        };
        let index = if self.bytes[0] == 0x12 {
            u16::from(self.bytes[1])
        } else {
            u16::from_be_bytes([self.bytes[1], self.bytes[2]])
        };
        Some((index, tags))
    }

    fn destinations(&self, targets: &mut Vec<u16>) -> Result<()> {
        let mut push = |offset: i32| -> Result<()> {
            let position = i64::try_from(self.pc)? + i64::from(offset);
            targets.push(
                u16::try_from(position)
                    .map_err(|error| eyre!("Branch outside method ({error})"))?,
            );
            Ok(())
        };
        match self.bytes[0] {
            0x99..=0xa8 | 0xc6 | 0xc7 => {
                push(i16::from_be_bytes(self.bytes[1..].try_into()?).into())?;
            }
            0xc8 | 0xc9 => push(signed(self.bytes, 1)?)?,
            0xaa | 0xab => {
                let data = &self.bytes[4 - self.pc % 4..];
                push(signed(data, 0)?)?;
                if self.bytes[0] == 0xaa {
                    for row in data[12..].as_chunks::<4>().0 {
                        push(signed(row, 0)?)?;
                    }
                } else {
                    let mut last = None;
                    for row in data[8..].as_chunks::<8>().0 {
                        let key = signed(row, 0)?;
                        ensure!(last.is_none_or(|k| k < key), "Unsorted lookupswitch");
                        last = Some(key);
                        push(signed(row, 4)?)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn signed(data: &[u8], start: usize) -> Result<i32> {
    let part = data
        .get(start..start + 4)
        .ok_or_else(|| eyre!("Truncated branch data"))?;
    Ok(i32::from_be_bytes(part.try_into()?))
}

fn switch_width(rest: &[u8], pc: usize) -> Result<usize> {
    let offset = 4 - pc % 4;
    let data = rest
        .get(offset..)
        .ok_or_else(|| eyre!("Missing switch padding"))?;
    ensure!(
        rest[1..offset].iter().all(|b| *b == 0),
        "Invalid switch padding"
    );
    let width = if rest[0] == 0xaa {
        let low = i64::from(signed(data, 4)?);
        let high = i64::from(signed(data, 8)?);
        ensure!(high >= low, "Invalid tableswitch bounds");
        12 + 4 * (high - low + 1)
    } else {
        let pairs = i64::from(signed(data, 4)?);
        ensure!(pairs >= 0, "Negative lookupswitch pair count");
        8 + 8 * pairs
    };
    ensure!(width <= i64::try_from(data.len())?, "Truncated switch");
    Ok(offset + usize::try_from(width)?)
}

pub(super) fn instructions(code: &[u8]) -> impl Iterator<Item = Result<Instruction<'_>>> {
    let mut pc = 0;
    iter::from_fn(move || {
        if pc >= code.len() {
            return None;
        }
        let next = Instruction::read(code, pc);
        pc = match &next {
            Ok(op) => pc + op.bytes.len(),
            Err(_) => code.len(),
        };
        Some(next)
    })
}

pub(super) fn boundaries(code: &[u8], pool: &Pool) -> Result<Vec<bool>> {
    let mut starts = vec![false; code.len()];
    let mut targets = Vec::new();
    for op in instructions(code) {
        let op = op?;
        starts[op.pc] = true;
        if let Some((index, tags)) = op.reference() {
            pool.get(index, tags)?;
        }
        op.destinations(&mut targets)?;
    }
    for target in targets {
        ensure!(
            starts.get(usize::from(target)) == Some(&true),
            "Branch to non-instruction at {target}"
        );
    }
    Ok(starts)
}
