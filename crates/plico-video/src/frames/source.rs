use super::*;

pub(super) enum Source<T> {
    #[cfg(not(target_arch = "wasm32"))]
    Worker(worker::Worker<T>),
    Memory {
        frames: Vec<Timed<T>>,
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
                *next = frames
                    .partition_point(|f| f.end() <= target)
                    .min(frames.len() - 1);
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
                let mut frame = frames[*next].clone();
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
            Self::Memory { frames, .. } => frames.clear(),
        }
    }
}
