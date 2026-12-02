use super::{Player, RING};

impl Player {
    fn fill_frame(&mut self) -> bool {
        if self.input_at == self.input_end && self.source_end.is_none() {
            let range = self.looping.then_some((self.start, self.end));
            let dst = &mut self.input[..256 * self.channels];
            let (frames, ended) = if let Some(stretch) = &mut self.stretch {
                stretch.read(dst, self.preserves_pitch, self.speed, |buf| {
                    self.source.read(buf, range)
                })
            } else {
                self.source.read(dst, range)
            };
            if frames == 0 {
                if !ended {
                    return false;
                }
                self.source_end = Some(self.head);
            }
            self.input_at = 0;
            self.input_end = frames * self.channels;
        }
        if let Some(stretch) = &mut self.stretch {
            stretch.tag(
                self.head,
                (self.input_at < self.input_end).then_some(self.input_at / self.channels),
            );
        }
        let pair = if self.input_at < self.input_end {
            let at = self.input_at;
            self.input_at += self.channels;
            [self.input[at], self.input[at + self.channels - 1]]
        } else {
            [0.; 2]
        };
        self.ring[self.head as usize % RING] = pair;
        self.head += 1;
        true
    }

    fn render(&mut self, out: &mut [[f32; 2]], master: f32) -> usize {
        if !self.active {
            return 0;
        }
        let level = if self.playing {
            self.volume * master
        } else {
            0.
        };
        self.gain.target(
            self.channels == 1,
            level,
            self.pan,
            std::mem::take(&mut self.snap),
        );
        let step = self.resample_step(self.speed, self.preserves_pitch);
        for (i, pair) in out.iter_mut().enumerate() {
            let advance = self.phase as u64;
            let Some(next) = self.frame.checked_add(advance) else {
                self.finish();
                return i;
            };
            let Some(ahead) = next.checked_add(self.resampler.reach() as u64) else {
                self.finish();
                return i;
            };
            while self.head <= ahead {
                if self.head == u64::MAX || self.source_end.is_some_and(|end| next >= end) {
                    self.frame = next;
                    self.finish();
                    return i;
                }
                if !self.fill_frame() {
                    return i;
                }
            }
            self.frame = next;
            self.phase -= advance as f64;
            if self.source_end.is_some_and(|end| next >= end) {
                self.finish();
                return i;
            }
            let sample = self.resampler.sample(self.phase, |offset| {
                self.ring[next.wrapping_add_signed(i64::from(offset)) as usize % RING]
            });
            if !self.gain.apply(sample, pair, self.playing) {
                self.active = false;
                return i;
            }
            self.phase += step;
        }
        out.len()
    }
    fn finish(&mut self) {
        if let Some(end) = self.source_end {
            self.frame = end;
            self.phase = 0.;
        }
        if self.playing {
            self.listeners.notify();
        }
        self.active = false;
        self.playing = false;
        self.ended = true;
    }
}

/// Mix all players into one stereo block, clipping only after summing the voices.
/// The return value includes paused players while they finish fading out.
pub fn mix<'a>(
    output: &mut [[f32; 2]],
    players: impl IntoIterator<Item = &'a mut Player>,
    master: f32,
) -> bool {
    mix_with_latency(output, players, master, 0)
}

/// Mix with a device queue holding at most `held_frames` of 48-kHz output.
/// The heard cursor advances as the queue fills, including blocks of silence.
pub fn mix_with_latency<'a>(
    output: &mut [[f32; 2]],
    players: impl IntoIterator<Item = &'a mut Player>,
    master: f32,
    held_frames: u64,
) -> bool {
    output.fill([0.; 2]);
    let mut active = false;
    for player in players {
        let start = player.source_position();
        let advanced = player.render(
            output,
            if master.is_finite() {
                master.max(0.)
            } else {
                0.
            },
        );
        player.timeline.record(
            output.len(),
            advanced,
            start,
            player.source_position(),
            held_frames,
        );
        active |= player.active;
    }
    for pair in output {
        for sample in pair {
            *sample = sample.clamp(-1., 1.);
        }
    }
    active
}
