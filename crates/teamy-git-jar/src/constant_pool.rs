//! JVMS §4.4. Resolve only the expected kind of reference at each step.
//! Constant-pool references in untrusted input must never trigger recursion.
use super::class_reader::Reader;
use eyre::Result;
use eyre::ensure;
use eyre::eyre;
use simd_cesu8::mutf8;
use std::borrow::Cow;

#[derive(Debug)]
pub(super) struct Pool<'a> {
    entries: Vec<Constant<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Constant<'a> {
    pub tag: u8,
    pub bytes: &'a [u8],
    pub text: Option<Cow<'a, str>>,
}

impl Constant<'_> {
    const RESERVED: Self = Self {
        tag: 0,
        bytes: &[],
        text: None,
    };

    /// Call only after matching the tag. Each constant has a checked width.
    pub fn index(&self, start: usize) -> u16 {
        u16::from_be_bytes([self.bytes[start], self.bytes[start + 1]])
    }
}

impl<'a> Pool<'a> {
    pub fn read(input: &mut Reader<'a>) -> Result<Self> {
        let count = usize::from(input.u2()?);
        ensure!(
            count > 0 && count <= input.bytes().len() + 1,
            "Invalid constant pool length"
        );
        let mut entries = Vec::with_capacity(count);
        entries.push(Constant::RESERVED);
        while entries.len() < count {
            let tag = input.u1()?;
            let size = match tag {
                1 => usize::from(input.u2()?),
                3 | 4 | 9..=12 | 17 | 18 => 4,
                5 | 6 => 8,
                7 | 8 | 16 | 19 | 20 => 2,
                15 => 3,
                _ => {
                    eyre::bail!("Unsupported constant tag {tag}");
                }
            };
            let bytes = input.take(size)?;
            let text = if tag == 1 { decode(bytes)? } else { None };
            entries.push(Constant { tag, bytes, text });
            if matches!(tag, 5 | 6) {
                ensure!(entries.len() < count, "Missing second constant pool slot");
                entries.push(Constant::RESERVED);
            }
        }
        let pool = Self { entries };
        pool.validate()?;
        Ok(pool)
    }

    pub fn all(&self) -> &[Constant<'a>] {
        &self.entries
    }

    pub fn get(&self, index: u16, tags: &[u8]) -> Result<&Constant<'a>> {
        let slot = self
            .entries
            .get(usize::from(index))
            .ok_or_else(|| eyre!("Missing constant #{index}"))?;
        ensure!(
            slot.tag != 0 && tags.contains(&slot.tag),
            "Wrong constant type at #{index}"
        );
        Ok(slot)
    }

    pub fn utf8(&self, index: u16) -> Result<&str> {
        self.get(index, &[1])?
            .text
            .as_deref()
            .ok_or_else(|| eyre!("Unsupported UTF-16 code unit in symbol #{index}"))
    }

    pub fn class(&self, index: u16) -> Result<&str> {
        self.utf8(self.get(index, &[7])?.index(0))
    }

    fn validate(&self) -> Result<()> {
        for entry in self.all() {
            match entry.tag {
                8 => {
                    self.get(entry.index(0), &[1])?;
                }
                7 | 16 | 19 | 20 => {
                    self.utf8(entry.index(0))?;
                }
                9..=11 => {
                    self.get(entry.index(0), &[7])?;
                    self.get(entry.index(2), &[12])?;
                }
                12 => {
                    self.utf8(entry.index(0))?;
                    self.utf8(entry.index(2))?;
                }
                15 => {
                    let tags: &[u8] = match entry.bytes[0] {
                        1..=4 => &[9],
                        5 | 8 => &[10],
                        6 | 7 => &[10, 11],
                        9 => &[11],
                        _ => {
                            eyre::bail!("Invalid method handle kind");
                        }
                    };
                    self.get(entry.index(1), tags)?;
                }
                17 | 18 => {
                    // The first index names a bootstrap method, outside the pool.
                    self.get(entry.index(2), &[12])?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

// Java literals can carry lone UTF-16 code units (for example serialized
// ANTLR automata). Keep those bytes opaque. Only the ordinary, losslessly
// decoded case can participate in method identity or attribute names.
fn decode(bytes: &[u8]) -> Result<Option<Cow<'_, str>>> {
    if let Ok(value) = mutf8::decode_strict(bytes) {
        return Ok(Some(value));
    }
    let mut tail = bytes;
    while let Some(start) = tail
        .windows(3)
        .position(|part| matches!(part, [0xed, 0xa0..=0xbf, 0x80..=0xbf]))
    {
        mutf8::decode_strict(&tail[..start])
            .map_err(|error| eyre!("Invalid modified UTF-8 ({error})"))?;
        tail = &tail[start + 3..];
    }
    mutf8::decode_strict(tail).map_err(|error| eyre!("Invalid modified UTF-8 ({error})"))?;
    Ok(None)
}
