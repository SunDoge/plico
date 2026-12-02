// WSOLA normalized correlation. At high rates, search at roughly 16 kHz,
// then evaluate every full-rate offset around the strongest candidate.
pub(super) struct Search {
    input: Vec<f32>,
    tail: Vec<f32>,
    stride: usize,
}
impl Search {
    pub fn new(hop: usize, delta: usize, rate: u32) -> Self {
        Self {
            input: vec![0.; 2 * delta + hop + 1],
            tail: vec![0.; hop],
            stride: (rate as usize / 16_000).max(1),
        }
    }
    pub fn best(&mut self, input: &[f32], tail: &[f32], channels: usize, span: usize) -> usize {
        let mono = &mut self.input[..span + self.tail.len()];
        let mix = |dst: &mut [f32], src: &[f32]| {
            if channels == 1 {
                dst.copy_from_slice(&src[..dst.len()]);
            } else {
                for (out, pair) in dst.iter_mut().zip(src.as_chunks::<2>().0) {
                    *out = pair[0] + pair[1];
                }
            }
        };
        mix(mono, input);
        mix(&mut self.tail, tail);
        let score = |offset: usize, stride: usize| {
            let mut xy = 0.;
            let mut yy: f32 = 0.;
            for j in (0..self.tail.len()).step_by(stride) {
                let v = mono[offset + j];
                xy += self.tail[j] * v;
                yy += v * v;
            }
            if yy == 0. { 0. } else { xy / yy.sqrt() }
        };
        let find = |lo, hi, stride| {
            let mut best = lo;
            let mut peak = f32::NEG_INFINITY;
            for i in (lo..=hi).step_by(stride) {
                let v = score(i, stride);
                if v > peak {
                    peak = v;
                    best = i;
                }
            }
            best
        };
        let coarse = find(0, span, self.stride);
        if self.stride == 1 {
            coarse
        } else {
            find(
                coarse.saturating_sub(self.stride - 1),
                (coarse + self.stride - 1).min(span),
                1,
            )
        }
    }
}
