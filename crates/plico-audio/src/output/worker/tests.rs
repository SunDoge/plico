use super::*;
use crate::Sound;
use std::sync::{Arc, Mutex, mpsc};

fn shared() -> Shared {
    let sound = Sound::new(OUTPUT_RATE, 1, vec![0.; OUTPUT_RATE as usize * 3]).unwrap();
    Shared {
        players: Mutex::new(vec![Player::from_sound(Arc::new(sound))]),
        state: Mutex::new(OutputState::Stopped),
        error: Mutex::default(),
    }
}

#[test]
fn null_clock_advances_players_retries_and_skips_host_sleep() {
    let shared = shared();
    lock(&shared.players)[0].play();
    let mut worker = Worker {
        shared: &shared,
        mode: Mode::Idle,
        generation: 0,
        open: |epoch| {
            if epoch == 1 {
                Err(OutputError::NoDevice)
            } else {
                Ok((
                    (),
                    Format {
                        rate: 44_100,
                        channels: 1,
                    },
                ))
            }
        },
    };
    worker.open_if_active(Duration::ZERO);
    assert_eq!(*lock(&shared.state), OutputState::SilentFallback);
    assert_eq!(worker.tick(Duration::ZERO), Some(NULL_TICK));
    assert_eq!(lock(&shared.players)[0].mixed_position(), NULL_TICK);
    worker.tick(Duration::from_millis(75));
    assert_eq!(worker.tick(Duration::from_millis(75)), Some(Duration::ZERO));
    assert_eq!(worker.tick(Duration::from_millis(250)), Some(NULL_TICK));
    assert_eq!(lock(&shared.players)[0].mixed_position(), NULL_TICK * 4);
    worker.tick(RETRY - Duration::from_millis(1));
    assert_eq!(worker.generation, 1);
    worker.tick(RETRY);
    assert_eq!(worker.generation, 2);
    assert_eq!(
        *lock(&shared.state),
        OutputState::Device {
            sample_rate: 44_100,
            channels: 1
        }
    );
    assert!(matches!(*lock(&shared.error), Some(OutputError::NoDevice)));
}

#[test]
fn only_current_fatal_device_errors_reopen_and_idle_wakes_on_play() {
    let shared = shared();
    let mut worker = Worker {
        shared: &shared,
        mode: Mode::Stopped,
        generation: 0,
        open: |_| {
            Ok((
                (),
                Format {
                    rate: OUTPUT_RATE,
                    channels: 2,
                },
            ))
        },
    };
    let send = |worker: &mut Worker<'_, _, _>, cmd| worker.command(cmd, Duration::ZERO);
    send(&mut worker, Command::Start(mpsc::channel().0));
    assert_eq!(*lock(&shared.state), OutputState::Idle);
    assert_eq!(worker.generation, 0);
    lock(&shared.players)[0].play();
    send(&mut worker, Command::Wake);
    assert_eq!(worker.generation, 1);
    let error = |epoch, kind| Command::Error(epoch, cpal::Error::from(kind));
    send(&mut worker, error(1, cpal::ErrorKind::Xrun));
    assert_eq!(worker.generation, 1);
    send(&mut worker, error(1, cpal::ErrorKind::DeviceNotAvailable));
    assert_eq!(worker.generation, 2);
    send(&mut worker, error(1, cpal::ErrorKind::DeviceNotAvailable));
    send(&mut worker, Command::Idle(1));
    assert_eq!(worker.generation, 2);
    assert!(matches!(worker.mode, Mode::Device(())));
    lock(&shared.players)[0].pause();
    send(&mut worker, Command::Idle(2));
    assert!(matches!(worker.mode, Mode::Idle));
    lock(&shared.players)[0].play();
    send(&mut worker, Command::Wake);
    assert_eq!(worker.generation, 3);
    send(&mut worker, Command::Stop(mpsc::channel().0));
    send(&mut worker, Command::Wake);
    assert_eq!(*lock(&shared.state), OutputState::Stopped);
    assert_eq!(worker.generation, 3);
}

#[test]
fn five_seconds_of_uninterrupted_idle_frames_close_once() {
    let mut idle = IdleFrames::new(44_100);
    assert!(!idle.observe(false, 220_499));
    assert!(!idle.observe(true, 1));
    assert!(!idle.observe(false, 220_499));
    assert!(idle.observe(false, 1));
    assert!(!idle.observe(false, 128));
}
