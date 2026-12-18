use smithay_client_toolkit::seat::keyboard::{KeyEvent, RepeatInfo};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct Timing {
    delay: Duration,
    interval: Duration,
}

struct Press {
    code: u32,
    time: u32,
    started: Instant,
    next: Instant,
    repeated: bool,
}

#[derive(Default)]
pub(super) struct Repeat {
    timing: Option<Timing>,
    press: Option<Press>,
}

impl Repeat {
    pub fn reset(&mut self, keyboard_version: u32) {
        self.stop();
        // Use the legacy defaults from winit-wayland, revision
        // d597ced770f3263f66ab901cc27bf7984e314465 (licenses/Winit-Apache-2.0.txt).
        self.timing = (keyboard_version < 4).then_some(Timing {
            delay: Duration::from_millis(200),
            interval: Duration::from_millis(40),
        });
    }

    pub fn update(&mut self, info: RepeatInfo, now: Instant) {
        self.timing = match info {
            RepeatInfo::Disable => {
                self.stop();
                None
            }
            RepeatInfo::Repeat { delay, rate } => {
                let delay = Duration::from_millis(u64::from(delay));
                let interval = Duration::from_nanos((1_000_000_000 / u64::from(rate.get())).max(1));
                if let Some(press) = &mut self.press {
                    press.next = if press.repeated {
                        now + interval
                    } else {
                        (press.started + delay).max(now)
                    };
                }
                Some(Timing { delay, interval })
            }
        };
    }

    pub fn start(&mut self, event: &KeyEvent, now: Instant) {
        if let Some(timing) = self.timing {
            self.press = Some(Press {
                code: event.raw_code,
                time: event.time,
                started: now,
                next: now + timing.delay,
                repeated: false,
            });
        }
    }

    pub fn release(&mut self, code: u32) {
        self.press.take_if(|press| press.code == code);
    }

    pub fn stop(&mut self) {
        self.press = None;
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.press.as_ref().map(|press| press.next)
    }

    pub fn poll(&mut self, now: Instant) -> Option<(u32, u32)> {
        let timing = self.timing?;
        let press = self.press.as_mut().filter(|press| press.next <= now)?;
        // Skip missed repeats after a stalled frame. Do not inject a burst.
        press.next = now + timing.interval;
        press.repeated = true;
        let time = press
            .time
            .wrapping_add(now.duration_since(press.started).as_millis() as u32);
        Some((press.code, time))
    }
}
