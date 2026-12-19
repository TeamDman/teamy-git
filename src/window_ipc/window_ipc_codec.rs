use super::WindowIpcError as Error;
use super::WindowRpcErrorKind as Kind;
use super::WindowRpcResponse as Response;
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
        Self::write_bytes(writer, &bytes).await
    }
    async fn write_bytes<W: AsyncWrite + Unpin>(writer: &mut W, bytes: &[u8]) -> Result<(), Error> {
        Self::check_len(bytes.len())?;
        writer
            .write_u32_le(u32::try_from(bytes.len()).map_err(Error::transport)?)
            .await
            .map_err(Error::transport)?;
        writer.write_all(bytes).await.map_err(Error::transport)?;
        writer.flush().await.map_err(Error::transport)
    }
    /// # Errors
    /// Rejects malformed, oversized and truncated frames.
    pub async fn read_frame<R: AsyncRead + Unpin, T: Facet<'static>>(
        reader: &mut R,
    ) -> Result<T, Error> {
        let bytes = Self::read_bytes(reader).await?;
        // Parser diagnostics can include the secret-bearing source.
        facet_json::from_slice(&bytes).map_err(|_err| Error::transport("invalid frame JSON"))
    }
    async fn read_bytes<R: AsyncRead + Unpin>(reader: &mut R) -> Result<Vec<u8>, Error> {
        let len = reader.read_u32_le().await.map_err(Error::transport)? as usize;
        Self::check_len(len)?;
        let mut bytes = vec![0; len];
        reader
            .read_exact(&mut bytes)
            .await
            .map_err(Error::transport)?;
        Ok(bytes)
    }
    pub(super) async fn write_response<W: AsyncWrite + Unpin>(
        writer: &mut W,
        response: &Response,
    ) -> Result<(), Error> {
        if let Response::Capture(payload) = response {
            if Self::check_len(payload.png_bytes.len()).is_err() {
                return Self::write_frame(writer, &Response::error(Kind::CaptureUnavailable, format!("PNG size {} is outside the IPC frame range 1..={MAX_WINDOW_IPC_FRAME_BYTES}",payload.png_bytes.len()))).await;
            }
            Self::write_frame(writer, response).await?;
            Self::write_bytes(writer, &payload.png_bytes).await
        } else {
            Self::write_frame(writer, response).await
        }
    }
    pub(super) async fn read_response<R: AsyncRead + Unpin>(
        reader: &mut R,
    ) -> Result<Response, Error> {
        let mut response = Self::read_frame(reader).await?;
        if let Response::Capture(payload) = &mut response {
            payload.png_bytes = Self::read_bytes(reader).await?;
        }
        Ok(response)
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
