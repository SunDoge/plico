use crate::{Decoder, Error, Result, Sound};

/// An independently seekable cursor over a decoded sound.
pub struct SoundReader<'a> {
    sound: &'a Sound,
    offset: usize,
}
impl Sound {
    pub fn decoder(&self) -> SoundReader<'_> {
        SoundReader {
            sound: self,
            offset: 0,
        }
    }
}
impl Decoder for SoundReader<'_> {
    fn channels(&self) -> u16 {
        self.sound.channels
    }
    fn sample_rate(&self) -> u32 {
        self.sound.sample_rate
    }
    fn frame_count(&self) -> Option<u64> {
        Some((self.sound.samples.len() / usize::from(self.channels())) as u64)
    }
    fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize> {
        let ch = usize::from(self.channels());
        if dst.len() < ch {
            return Err(Error::Invalid {
                reason: "destination cannot hold a whole frame",
            });
        }
        let count = (dst.len() / ch * ch).min(self.sound.samples.len() - self.offset);
        dst[..count].copy_from_slice(&self.sound.samples[self.offset..self.offset + count]);
        self.offset += count;
        Ok(count)
    }
    fn seek_frame(&mut self, frame: u64) -> Result<()> {
        self.offset = usize::try_from(frame)
            .ok()
            .and_then(|f| f.checked_mul(usize::from(self.channels())))
            .filter(|&n| n <= self.sound.samples.len())
            .ok_or(Error::Invalid {
                reason: "seek out of range",
            })?;
        Ok(())
    }
}
