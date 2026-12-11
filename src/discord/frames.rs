use anyhow::{Context, Result};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub async fn read_frame<R>(reader: &mut R) -> Result<(u32, serde_json::Value)>
where
    R: AsyncReadExt + Unpin,
{
    let mut header_buf = [0; 8];
    reader
        .read_exact(&mut header_buf)
        .await
        .context("Failed to read frame header")?;

    let opcode = u32::from_le_bytes(header_buf[0..4].try_into().unwrap());
    let length = u32::from_le_bytes(header_buf[4..8].try_into().unwrap()) as usize;

    let mut payload_buf = vec![0; length];
    reader
        .read_exact(&mut payload_buf)
        .await
        .context("Failed to read frame payload")?;

    let payload_json =
        serde_json::from_slice(&payload_buf).context("Failed to parse frame payload as JSON")?;
    Ok((opcode, payload_json))
}

pub async fn write_frame<W>(
    writer: &mut W,
    opcode: u32,
    payload: impl Into<serde_json::Value>,
) -> Result<()>
where
    W: AsyncWriteExt + Unpin,
{
    let payload_str =
        serde_json::to_string(&payload.into()).context("Failed to serialize frame payload")?;
    let len = payload_str.len() as u32;

    let mut buf = Vec::with_capacity(8 + payload_str.len());
    buf.extend_from_slice(&opcode.to_le_bytes());
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(payload_str.as_bytes());

    writer
        .write_all(&buf)
        .await
        .context("Failed to write frame")?;

    Ok(())
}
