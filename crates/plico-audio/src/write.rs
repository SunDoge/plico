use crate::{Error, Result, Sound};
use std::io::Write;

impl Sound {
    /// Write standard signed 16-bit PCM. Full scale and non-finite samples
    /// match MyGO: saturate at the limits, and replace NaN with silence.
    pub fn write_wav(&self, mut writer: impl Write) -> Result<()> {
        let stride = self.channels * 2;
        let byte_rate = self
            .sample_rate
            .checked_mul(u32::from(stride))
            .ok_or(Error::Invalid {
                reason: "WAVE byte rate overflow",
            })?;
        let len = u32::try_from(self.samples.len())
            .ok()
            .and_then(|n| n.checked_mul(2))
            .filter(|&n| n <= u32::MAX - 36)
            .ok_or(Error::Invalid {
                reason: "WAVE exceeds RIFF size limit",
            })?;
        writer.write_all(b"RIFF")?;
        writer.write_all(&(36 + len).to_le_bytes())?;
        writer.write_all(b"WAVEfmt ")?;
        writer.write_all(&16_u32.to_le_bytes())?;
        writer.write_all(&1_u16.to_le_bytes())?;
        writer.write_all(&self.channels.to_le_bytes())?;
        writer.write_all(&self.sample_rate.to_le_bytes())?;
        writer.write_all(&byte_rate.to_le_bytes())?;
        writer.write_all(&stride.to_le_bytes())?;
        writer.write_all(&16_u16.to_le_bytes())?;
        writer.write_all(b"data")?;
        writer.write_all(&len.to_le_bytes())?;
        let mut buf = [0; 8192];
        for chunk in self.samples.chunks(4096) {
            for (sample, pair) in chunk.iter().zip(buf.as_chunks_mut::<2>().0.iter_mut()) {
                let pcm = (sample.clamp(-1., 1.) * 32768.).round() as i16;
                pair.copy_from_slice(&pcm.to_le_bytes());
            }
            writer.write_all(&buf[..chunk.len() * 2])?;
        }
        Ok(())
    }
}
