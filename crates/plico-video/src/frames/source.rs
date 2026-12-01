use super::*;

pub(super) enum Source<T> {
    #[cfg(not(target_arch = "wasm32"))]
    Worker(worker::Worker<T>),
    Memory {
        frames: FrameTable<T>,
        next: usize,
        looping: bool,
    },
}

impl<T> Source<T> {
    pub(super) fn seek(&mut self, target: Duration) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Worker(worker) => worker.seek(target),
            Self::Memory { frames, next, .. } => {
                *next = frames.at(target);
            }
        }
    }
    pub(super) fn read(&mut self) -> Option<Packet<T>> {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Worker(worker) => worker.read(),
            Self::Memory {
                frames,
                next,
                looping,
            } => {
                let wrap = *next == frames.len();
                if wrap && !*looping {
                    return Some(Packet::End);
                }
                if wrap {
                    *next = 0;
                }
                let mut frame = match frames.get(*next) {
                    Ok(frame) => frame,
                    Err(error) => return Some(Packet::Error(error)),
                };
                frame.wrapped = wrap;
                *next += 1;
                Some(Packet::Frame(frame))
            }
        }
    }
    pub(super) fn set_loop(&mut self, enabled: bool) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Worker(worker) => worker.set_loop(enabled),
            Self::Memory { looping, .. } => *looping = enabled,
        }
    }
    pub(super) fn active(&self, _enabled: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Self::Worker(worker) = self {
            worker.active(_enabled);
        }
    }
    pub(super) fn close(&mut self) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Worker(worker) => worker.close(),
            Self::Memory { frames, .. } => *frames = FrameTable::Ready(Vec::new()),
        }
    }
}

/// Small clips can keep immutable images; animated files keep an indexed timeline and a
/// compositor. Both use the same synchronous seek/clock path on every target.
pub(super) enum FrameTable<T> {
    Ready(Vec<Timed<T>>),
    Indexed {
        ends: Vec<Duration>,
        image: Box<dyn FnMut(usize) -> DecodeResult<T> + Send + Sync>,
    },
}

impl<T> FrameTable<T> {
    fn len(&self) -> usize {
        match self {
            Self::Ready(frames) => frames.len(),
            Self::Indexed { ends, .. } => ends.len(),
        }
    }
    fn at(&self, target: Duration) -> usize {
        match self {
            Self::Ready(frames) => frames.partition_point(|f| f.end() <= target),
            Self::Indexed { ends, .. } => ends.partition_point(|end| *end <= target),
        }
        .min(self.len() - 1)
    }
    pub(super) fn get(&mut self, index: usize) -> Result<Timed<T>, FramePlayerError> {
        Ok(match self {
            Self::Ready(frames) => frames[index].clone(),
            Self::Indexed { ends, image } => {
                let start = index.checked_sub(1).map_or(Duration::ZERO, |i| ends[i]);
                Timed {
                    frame: Arc::new(VideoFrame {
                        image: image(index)
                            .map_err(|source| FramePlayerError::Decode { source })?,
                        duration: ends[index] - start,
                    }),
                    start,
                    wrapped: false,
                }
            }
        })
    }
}
