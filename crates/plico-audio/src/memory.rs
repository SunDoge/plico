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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{hint::black_box, time::Instant};

    #[test]
    fn sound_read_reserves_known_length_and_discards_excess_after_seek() {
        let pcm = Sound::new(48_000, 2, vec![0.25; 10_202]).unwrap();
        let decoded = Sound::read(&mut pcm.decoder()).unwrap();
        assert_eq!(decoded.samples(), pcm.samples());
        assert_eq!(decoded.samples.capacity(), pcm.samples.len());

        let mut tail = pcm.decoder();
        tail.seek_frame(5_099).unwrap();
        let decoded = Sound::read(&mut tail).unwrap();
        assert_eq!(decoded.samples(), &[0.25; 4]);
        assert!(decoded.samples.capacity() <= 8);
        assert_eq!(Sound::read(&mut tail).unwrap().samples.capacity(), 0);
    }

    #[test]
    #[ignore = "release benchmark"]
    fn profile_sound_read() {
        for seconds in [10, 180] {
            let frames = seconds * 48_000;
            let pcm = Sound::new(
                48_000,
                2,
                (0..frames * 2)
                    .map(|index| (index % 257) as f32 / 128. - 1.)
                    .collect(),
            )
            .unwrap();
            let mut durations = Vec::with_capacity(20);
            for iteration in 0..24 {
                let mut decoder = pcm.decoder();
                let start = Instant::now();
                let sound = black_box(Sound::read(&mut decoder).unwrap());
                let elapsed = start.elapsed();
                assert_eq!(sound.samples().len(), frames * 2);
                if iteration >= 4 {
                    durations.push(elapsed);
                }
            }
            durations.sort_unstable();
            eprintln!(
                "{seconds}s stereo Sound::read: p50 {:?}, p95 {:?}",
                durations[10], durations[18]
            );
        }
    }
}
