use super::{OutputError, OutputState, Shared, lock};
use crate::{OUTPUT_RATE, Player, mix};
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};

pub(super) enum Command {
    Start(Sender<()>),
    Reopen(Sender<()>),
    Stop(Sender<()>),
    Wake,
    Idle(u64),
    Error(u64, cpal::Error),
    Shutdown,
}

pub(super) struct Format {
    pub rate: u32,
    pub channels: u16,
}

const NULL_BLOCK: usize = OUTPUT_RATE as usize / 100;
const NULL_TICK: Duration = Duration::from_millis(10);
const RETRY: Duration = Duration::from_secs(2);
const MAX_LATE: Duration = Duration::from_millis(100);

pub(super) struct IdleFrames {
    threshold: usize,
    frames: usize,
}
impl IdleFrames {
    pub fn new(rate: u32) -> Self {
        Self {
            threshold: rate as usize * 5,
            frames: 0,
        }
    }
    /// Signal once when five seconds of consecutive silent blocks have played.
    pub fn observe(&mut self, busy: bool, frames: usize) -> bool {
        let was_idle = self.frames >= self.threshold;
        self.frames = if busy {
            0
        } else {
            self.frames.saturating_add(frames)
        };
        !was_idle && self.frames >= self.threshold
    }
}

struct SilentClock {
    next: Duration,
    retry: Duration,
}
enum Mode<D> {
    Stopped,
    Idle,
    Device(D),
    Silent(SilentClock),
}

struct Worker<'a, D, F> {
    shared: &'a Shared,
    mode: Mode<D>,
    generation: u64,
    open: F,
}

impl<D, F: FnMut(u64) -> Result<(D, Format), OutputError>> Worker<'_, D, F> {
    fn close(&mut self, stopped: bool) {
        // Drop and join the device callback before clearing its position history.
        self.mode = if stopped { Mode::Stopped } else { Mode::Idle };
        for p in lock(&self.shared.players).iter_mut() {
            p.discard_output_latency();
        }
        *lock(&self.shared.state) = if stopped {
            OutputState::Stopped
        } else {
            OutputState::Idle
        };
    }

    fn open_if_active(&mut self, now: Duration) {
        if !matches!(self.mode, Mode::Idle)
            || !lock(&self.shared.players).iter().any(Player::playing)
        {
            return;
        }
        self.generation += 1;
        match (self.open)(self.generation) {
            Ok((dev, format)) => {
                self.mode = Mode::Device(dev);
                *lock(&self.shared.state) = OutputState::Device {
                    sample_rate: format.rate,
                    channels: format.channels,
                };
            }
            Err(err) => {
                *lock(&self.shared.error) = Some(err);
                self.mode = Mode::Silent(SilentClock {
                    next: now,
                    retry: now + RETRY,
                });
                *lock(&self.shared.state) = OutputState::SilentFallback;
            }
        }
    }

    fn command(&mut self, cmd: Command, now: Duration) -> bool {
        match cmd {
            Command::Start(ack) => {
                if matches!(self.mode, Mode::Stopped) {
                    self.close(false);
                }
                self.open_if_active(now);
                let _ = ack.send(());
            }
            Command::Stop(ack) => {
                self.close(true);
                let _ = ack.send(());
            }
            Command::Reopen(ack) => {
                self.close(false);
                self.open_if_active(now);
                let _ = ack.send(());
            }
            Command::Wake => self.open_if_active(now),
            Command::Idle(epoch) if self.live(epoch) => {
                if !lock(&self.shared.players).iter().any(Player::playing) {
                    self.close(false);
                }
            }
            Command::Error(epoch, err) if self.live(epoch) => {
                let rebuild = !matches!(
                    err.kind(),
                    cpal::ErrorKind::DeviceChanged
                        | cpal::ErrorKind::Xrun
                        | cpal::ErrorKind::RealtimeDenied
                );
                *lock(&self.shared.error) = Some(err.into());
                if rebuild {
                    self.close(false);
                    self.open_if_active(now);
                }
            }
            Command::Shutdown => {
                self.close(true);
                return false;
            }
            Command::Idle(_) | Command::Error(_, _) => {}
        }
        true
    }

    fn live(&self, epoch: u64) -> bool {
        self.generation == epoch && matches!(self.mode, Mode::Device(_))
    }

    fn tick(&mut self, now: Duration) -> Option<Duration> {
        let Mode::Silent(clock) = &mut self.mode else {
            return None;
        };
        if now >= clock.retry {
            self.close(false);
            self.open_if_active(now);
            return Some(Duration::ZERO);
        }
        if now >= clock.next {
            // A suspended host skips the missed device callbacks on resume.
            if now.saturating_sub(clock.next) > MAX_LATE {
                clock.next = now;
            }
            let mut block = [[0.; 2]; NULL_BLOCK];
            mix(&mut block, lock(&self.shared.players).iter_mut(), 1.);
            clock.next += NULL_TICK;
        }
        Some(clock.next.min(clock.retry).saturating_sub(now))
    }
}

pub(super) fn run<D>(
    shared: &Shared,
    rx: Receiver<Command>,
    open: impl FnMut(u64) -> Result<(D, Format), OutputError>,
) {
    let origin = Instant::now();
    let mut worker = Worker {
        shared,
        mode: Mode::Stopped,
        generation: 0,
        open,
    };
    loop {
        let cmd = match worker.tick(origin.elapsed()) {
            Some(wait) => match rx.recv_timeout(wait) {
                Ok(cmd) => cmd,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            },
            None => match rx.recv() {
                Ok(cmd) => cmd,
                Err(_) => break,
            },
        };
        if !worker.command(cmd, origin.elapsed()) {
            break;
        }
    }
}

#[cfg(test)]
mod tests;
