use super::{BATCH, Shared};
use crate::Decoder;

pub(super) fn run(
    shared: &Shared,
    mut decoder: impl Decoder,
    channels: usize,
    decoded: &mut [f32],
) {
    let mut rewound = false;
    let mut b = shared.buffer.lock().unwrap();
    while !b.closed {
        if b.seek.is_none() {
            if b.full || (b.eof && b.looping.is_none()) {
                b = shared.wake.wait(b).unwrap();
                continue;
            }
            if shared.limit - b.samples.len() < BATCH * shared.channels {
                b.full = true;
                continue;
            }
            if let Some(range) = b.looping {
                b.wrap |= b.eof || range.end.is_some_and(|end| b.frame >= end);
            }
        }
        let generation = b.generation;
        let requested = b.seek.take();
        if let Some(frame) = requested.or_else(|| b.looping.filter(|_| b.wrap).map(|r| r.start)) {
            drop(b);
            let ok = decoder.seek_frame(frame).is_ok();
            b = shared.buffer.lock().unwrap();
            if generation == b.generation {
                b.wrap = false;
                b.eof = !ok;
                b.frame = frame;
                rewound = requested.is_none();
                if !ok {
                    b.looping = None;
                }
            }
            continue;
        }

        drop(b);
        let batch = decoder.read_samples(decoded);
        if let Ok(count) = &batch
            && channels > 2
            && *count <= decoded.len()
        {
            keep_front_pair(decoded, *count / channels, channels);
        }
        b = shared.buffer.lock().unwrap();
        if b.closed || generation != b.generation {
            continue;
        }
        let Ok(count) = batch else {
            b.eof = true;
            b.looping = None;
            continue;
        };
        if count == 0 || count > decoded.len() || !count.is_multiple_of(channels) {
            b.eof = true;
            if count != 0 || rewound {
                // Malformed samples or an empty loop cannot make progress.
                b.looping = None;
            }
            continue;
        }
        rewound = false;
        let end = b.looping.and_then(|r| r.end).unwrap_or(u64::MAX);
        let frames = (count / channels)
            .min(usize::try_from(end.saturating_sub(b.frame)).unwrap_or(usize::MAX));
        b.samples.extend(&decoded[..frames * shared.channels]);
        b.frame = b.frame.saturating_add(frames as u64);
        b.wrap = b
            .looping
            .and_then(|r| r.end)
            .is_some_and(|end| b.frame >= end);
    }
}

fn keep_front_pair(samples: &mut [f32], frames: usize, channels: usize) {
    // Load both samples before writing. With three input channels, the
    // first channel can overlap the destination of its own frame.
    for i in 1..frames {
        let from = i * channels;
        let pair = [samples[from], samples[from + 1]];
        let to = i * 2;
        samples[to..to + 2].copy_from_slice(&pair);
    }
}

#[cfg(test)]
mod tests {
    use super::{BATCH, keep_front_pair};

    #[test]
    #[ignore = "manual multichannel compaction benchmark"]
    fn profile_stream_channel_compaction() {
        use std::{hint::black_box, time::Instant};

        for channels in [3, 6, 8, 64] {
            let input: Vec<_> = (0..BATCH * channels).map(|i| i as f32).collect();
            let mut data = input.clone();
            let mut samples = [0.; 25];
            const BATCHES: u32 = 1024;
            for sample in &mut samples {
                let start = Instant::now();
                for _ in 0..BATCHES {
                    keep_front_pair(black_box(&mut data), BATCH, black_box(channels));
                }
                *sample = start.elapsed().as_secs_f64() * 1e6 / f64::from(BATCHES);
            }
            data.copy_from_slice(&input);
            keep_front_pair(&mut data, BATCH, channels);
            for (i, pair) in data[..BATCH * 2].as_chunks::<2>().0.iter().enumerate() {
                assert_eq!(*pair, [input[i * channels], input[i * channels + 1]]);
            }
            samples.sort_by(f64::total_cmp);
            eprintln!(
                "{channels} channels: {:.3} µs per 2048-frame batch",
                samples[12]
            );
        }
    }
}
