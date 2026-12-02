//! Native desktop playback through CPAL, following MyGO audio/output.go at
//! 2b2ff53d (licenses/MyGo-MIT.txt). See the `play-tone` example.
mod convert;
mod device;
mod worker;
use crate::{OUTPUT_RATE, Player};
use snafu::Snafu;
use std::{
    sync::{Arc, Mutex, MutexGuard, mpsc},
    thread,
};
use worker::Command;

#[derive(Debug, Snafu)]
pub enum OutputError {
    #[snafu(display("no default audio output device"))]
    NoDevice,
    #[snafu(display("no usable PCM output configuration"))]
    UnsupportedConfig,
    #[snafu(display("audio output: {source}"))]
    Device { source: cpal::Error },
    #[snafu(display("audio output worker: {source}"))]
    Worker { source: std::io::Error },
    #[snafu(display("audio output worker stopped"))]
    Disconnected,
}
impl From<cpal::Error> for OutputError {
    fn from(source: cpal::Error) -> Self {
        Self::Device { source }
    }
}

/// Current destination of the 48 kHz stereo mixer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputState {
    Stopped,
    Idle,
    Device {
        sample_rate: u32,
        channels: u16,
    },
    /// Playback advances on time while the host retries the default device.
    SilentFallback,
}

struct Shared {
    players: Mutex<Vec<Player>>,
    state: Mutex<OutputState>,
    error: Mutex<Option<OutputError>>,
}
fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|poison| poison.into_inner())
}

/// Owns players and an output worker. Device open, drop and retry run off the
/// audio callback. The worker sleeps with no open device when idle.
pub struct AudioOutput {
    shared: Arc<Shared>,
    tx: mpsc::Sender<Command>,
    worker: Option<thread::JoinHandle<()>>,
}

impl AudioOutput {
    /// Prepare playback without acquiring the device until a player is active.
    pub fn open_default(players: Vec<Player>) -> Result<Self, OutputError> {
        let shared = Arc::new(Shared {
            players: Mutex::new(players),
            state: Mutex::new(OutputState::Stopped),
            error: Mutex::default(),
        });
        let (tx, rx) = mpsc::channel();
        let state = shared.clone();
        let events = tx.clone();
        let worker = thread::Builder::new()
            .name("plico-audio-output".into())
            .spawn(move || {
                let backend = |generation| device::open(&state, &events, generation);
                worker::run(&state, rx, backend);
            })
            .map_err(|source| OutputError::Worker { source })?;
        Ok(Self {
            shared,
            tx,
            worker: Some(worker),
        })
    }

    pub fn state(&self) -> OutputState {
        *lock(&self.shared.state)
    }
    /// Device format when open, otherwise the silent mixer's format.
    pub fn sample_rate(&self) -> u32 {
        if let OutputState::Device { sample_rate, .. } = self.state() {
            sample_rate
        } else {
            OUTPUT_RATE
        }
    }
    pub fn channels(&self) -> u16 {
        if let OutputState::Device { channels, .. } = self.state() {
            channels
        } else {
            2
        }
    }

    /// Edit players between blocks. Starting a player wakes an idle device.
    pub fn with_players<R>(&self, edit: impl FnOnce(&mut Vec<Player>) -> R) -> R {
        let mut players = lock(&self.shared.players);
        let active = players.iter().any(Player::playing);
        let result = edit(&mut players);
        let wake = !active && players.iter().any(Player::playing);
        drop(players);
        if wake {
            let _ = self.tx.send(Command::Wake);
        }
        result
    }

    /// Enable playback. Device errors advance players silently and remain
    /// observable through `take_error`; the worker retries after two seconds.
    pub fn start(&mut self) -> Result<(), OutputError> {
        self.control(Command::Start)
    }
    pub fn reopen_default(&mut self) -> Result<(), OutputError> {
        self.control(Command::Reopen)
    }

    /// Disable automatic reopening and wait until the native stream closes.
    pub fn stop(&mut self) {
        let _ = self.control(Command::Stop);
    }
    pub fn take_error(&self) -> Option<OutputError> {
        lock(&self.shared.error).take()
    }

    fn control(&self, cmd: impl FnOnce(mpsc::Sender<()>) -> Command) -> Result<(), OutputError> {
        let (ack, done) = mpsc::channel();
        self.tx
            .send(cmd(ack))
            .map_err(|_| OutputError::Disconnected)?;
        done.recv().map_err(|_| OutputError::Disconnected)
    }
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
