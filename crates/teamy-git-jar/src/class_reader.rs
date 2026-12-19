//! A bounded class-file reader. Offsets stay relative to the original
//! class, including while reading the body of a nested attribute.
use eyre::Result;
use eyre::ensure;
use eyre::eyre;

#[derive(Debug)]
pub(super) struct Reader<'a> {
    input: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        Self { input, offset: 0 }
    }

    pub fn position(&self) -> usize {
        self.offset
    }

    pub fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let chunk = self
            .input
            .get(..len)
            .ok_or_else(|| eyre!("Truncated class at byte {}", self.offset))?;
        self.offset += len;
        self.input = &self.input[len..];
        Ok(chunk)
    }

    pub fn u1(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn u2(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into()?))
    }

    pub fn u4(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into()?))
    }

    pub fn block(&mut self) -> Result<Self> {
        let len = usize::try_from(self.u4()?)?;
        let offset = self.position();
        Ok(Self {
            input: self.take(len)?,
            offset,
        })
    }

    pub fn bytes(&self) -> &'a [u8] {
        self.input
    }

    pub fn finish(self) -> Result<()> {
        ensure!(
            self.input.is_empty(),
            "Unaccounted class bytes at offset {}",
            self.offset
        );
        Ok(())
    }
}
