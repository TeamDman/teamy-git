use super::WindowIpcError as Error;
use core::hint::black_box;
use facet::Facet;
use tokio::io::AsyncRead;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWrite;
use tokio::io::AsyncWriteExt;

pub const MAX_WINDOW_IPC_FRAME_BYTES: usize = 16 * 1024 * 1024;
#[derive(Debug)]
pub struct WindowIpcCodec;
impl WindowIpcCodec {
    fn check_len(len: usize) -> Result<(), Error> {
        if !(1..=MAX_WINDOW_IPC_FRAME_BYTES).contains(&len) {
            return Err(Error::transport("invalid frame length"));
        }
        Ok(())
    }
    /// # Errors
    /// Rejects oversized frames, serialization failures and broken streams.
    pub async fn write_frame<W: AsyncWrite + Unpin, T: Facet<'static>>(
        writer: &mut W,
        value: &T,
    ) -> Result<(), Error> {
        let bytes =
            facet_json::to_vec(value).map_err(|_err| Error::transport("cannot encode frame"))?;
        Self::check_len(bytes.len())?;
        writer
            .write_u32_le(u32::try_from(bytes.len()).map_err(Error::transport)?)
            .await
            .map_err(Error::transport)?;
        writer.write_all(&bytes).await.map_err(Error::transport)?;
        writer.flush().await.map_err(Error::transport)
    }
    /// # Errors
    /// Rejects malformed, oversized and truncated frames.
    pub async fn read_frame<R: AsyncRead + Unpin, T: Facet<'static>>(
        reader: &mut R,
    ) -> Result<T, Error> {
        let len = reader.read_u32_le().await.map_err(Error::transport)? as usize;
        Self::check_len(len)?;
        let mut bytes = vec![0; len];
        reader
            .read_exact(&mut bytes)
            .await
            .map_err(Error::transport)?;
        // Parser diagnostics can include the secret-bearing source.
        facet_json::from_slice(&bytes).map_err(|_err| Error::transport("invalid frame JSON"))
    }
    /// Token length is public. Accumulate every byte difference before branching.
    #[must_use]
    pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
        if left.len() != right.len() {
            return false;
        }
        let mut difference = 0;
        for (&a, &b) in left.iter().zip(right) {
            difference |= black_box(a ^ b);
        }
        black_box(difference) == 0
    }
}
