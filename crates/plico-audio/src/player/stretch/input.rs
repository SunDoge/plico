// Absolute source-frame window retained across overlap searches and stream underruns.
pub(super) struct Input {
    samples: Vec<f32>,
    channels: usize,
    pub base: u64,
    read: u64,
    frames: usize,
    pub end: Option<u64>,
}

impl Input {
    pub fn new(frames: usize, channels: usize) -> Self {
        Self {
            samples: vec![0.; frames * channels],
            channels,
            base: 0,
            read: 0,
            frames: 0,
            end: None,
        }
    }

    pub fn reset(&mut self, frame: u64, pending: &[f32]) {
        self.base = frame;
        self.frames = pending.len() / self.channels;
        self.read = frame.saturating_add(self.frames as u64);
        self.end = None;
        self.samples[..pending.len()].copy_from_slice(pending);
    }

    pub fn discard_before(&mut self, to: u64) {
        if to <= self.base {
            return;
        }
        let drop = (to - self.base).min(self.frames as u64) as usize;
        self.samples
            .copy_within(drop * self.channels..self.frames * self.channels, 0);
        self.frames -= drop;
        self.base = to;
    }

    pub fn fill(&mut self, to: u64, read: &mut impl FnMut(&mut [f32]) -> (usize, bool)) -> bool {
        let ch = self.channels;
        while self.end.is_none() && self.read < to {
            let skip = self.read < self.base;
            let dst = if skip {
                let count = (self.base - self.read).min((self.samples.len() / ch) as u64) as usize;
                &mut self.samples[..count * ch]
            } else {
                let upto = self.frames + (to - self.read) as usize;
                &mut self.samples[self.frames * ch..upto * ch]
            };
            let (frames, ended) = read(dst);
            if !skip {
                self.frames += frames;
            }
            self.read = self.read.saturating_add(frames as u64);
            if ended {
                self.end = Some(self.read);
            } else if frames == 0 {
                return false;
            }
        }
        if self.end.is_some() {
            let need = to.saturating_sub(self.base) as usize;
            if need > self.frames {
                self.samples[self.frames * ch..need * ch].fill(0.);
                self.frames = need;
            }
        }
        true
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples[..self.frames * self.channels]
    }

    pub fn pass(
        &mut self,
        dst: &mut [f32],
        read: &mut impl FnMut(&mut [f32]) -> (usize, bool),
    ) -> (usize, bool) {
        // A fast hop can have discarded past the decoder while a stream
        // starved. Finish that skip before switching to pass-through.
        if self.read < self.base && !self.fill(self.base, read) {
            return (0, false);
        }
        if let Some(end) = self.end {
            self.frames = self.frames.min(end.saturating_sub(self.base) as usize);
        }
        if self.frames > 0 {
            let count = self.samples().len().min(dst.len());
            dst[..count].copy_from_slice(&self.samples[..count]);
            let n = count / self.channels;
            self.discard_before(self.base.saturating_add(n as u64));
            return (n, false);
        }
        if self.end.is_some() {
            return (0, true);
        }
        let (n, ended) = read(dst);
        self.read = self.read.saturating_add(n as u64);
        self.base = self.read;
        if ended {
            self.end = Some(self.read);
        }
        (n, ended)
    }
}
