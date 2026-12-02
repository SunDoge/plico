use crate::{Sound, Stream};
use std::sync::Arc;

pub(super) enum Source {
    Clip { sound: Arc<Sound>, offset: usize },
    Stream(Stream),
}
impl Source {
    pub fn seek(&mut self, frame: u64) {
        match self {
            Self::Clip { sound, offset } => {
                *offset = frame as usize * usize::from(sound.channels())
            }
            Self::Stream(stream) => {
                stream.seek_frame(frame);
            }
        }
    }
    pub fn set_loop(&mut self, enabled: bool, start: u64, end: Option<u64>) {
        if let Self::Stream(stream) = self {
            stream.set_loop(enabled, start, end);
        }
    }
    /// Return the number of interleaved frames and whether the source has ended.
    pub fn read(&mut self, dst: &mut [f32], range: Option<(u64, Option<u64>)>) -> (usize, bool) {
        match self {
            Self::Stream(stream) => stream.read(dst),
            Self::Clip { sound, offset } => {
                let ch = usize::from(sound.channels());
                let samples = sound.samples();
                let limit = range
                    .and_then(|(_, e)| e)
                    .map_or(samples.len(), |end| end as usize * ch);
                let mut filled = 0;
                while filled < dst.len() {
                    if *offset >= limit {
                        let Some((start, _)) = range.filter(|_| limit > 0) else {
                            return (filled / ch, true);
                        };
                        *offset = start as usize * ch;
                        if *offset >= limit {
                            *offset = 0;
                        }
                    }
                    let n = (dst.len() - filled).min(limit - *offset);
                    dst[filled..filled + n].copy_from_slice(&samples[*offset..*offset + n]);
                    *offset += n;
                    filled += n;
                }
                (filled / ch, false)
            }
        }
    }
}
