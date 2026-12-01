#![cfg(not(target_arch = "wasm32"))]
use plico_video::{Error, Player, PlayerOptions, Snapshot};
use std::{
    sync::{Arc, Weak},
    thread,
    time::{Duration, Instant},
};

// A seekable 10 fps YUV4MPEG2 fixture including embedded NULs. Its duration
// distinguishes successive loads without requiring ffmpeg or a sample file.
fn clip(frames: usize) -> Arc<[u8]> {
    let mut file = b"YUV4MPEG2 W8 H8 F10:1 Ip A1:1 C420jpeg\n".to_vec();
    for index in 0..frames {
        file.extend_from_slice(b"FRAME\n");
        file.extend_from_slice(&[if index < frames / 2 { 16 } else { 232 }; 64]);
        file.extend_from_slice(&[0; 16]);
        file.extend_from_slice(&[128; 16]);
    }
    file.into()
}
fn wait(player: &Player, ready: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let state = player.snapshot();
        assert!(state.error.is_none(), "{state:?}");
        if ready(&state) {
            return state;
        }
        assert!(Instant::now() < deadline, "timeout: {state:?}");
        thread::sleep(Duration::from_millis(10));
    }
}
fn released(weak: &Weak<[u8]>) {
    let deadline = Instant::now() + Duration::from_secs(4);
    while weak.strong_count() != 0 {
        assert!(Instant::now() < deadline, "input retained");
        thread::sleep(Duration::from_millis(10));
    }
}
#[test]
fn plays_replaces_seeks_and_releases_memory_files() {
    let options = PlayerOptions {
        width: 16,
        height: 16,
        muted: true,
        ..PlayerOptions::default()
    };
    assert!(matches!(
        Player::from_bytes(Vec::new(), options.clone()),
        Err(Error::EmptyInput)
    ));
    let first = clip(60);
    let previous = Arc::downgrade(&first);
    let player = Player::from_bytes(first, options).unwrap();
    wait(&player, |s| s.frames > 1 && (s.duration - 6.).abs() < 0.05);
    assert!(matches!(
        player.load_bytes(Vec::new()),
        Err(Error::EmptyInput)
    ));
    player.pause(true).unwrap();
    let before = wait(&player, |s| s.paused);
    player.seek(3.5).unwrap();
    wait(&player, |s| {
        (s.position - 3.5).abs() < 0.11 && s.frames > before.frames
    });
    let second = clip(30);
    let last = Arc::downgrade(&second);
    player.load_bytes(second).unwrap();
    wait(&player, |s| {
        !s.paused && (s.duration - 3.).abs() < 0.05 && s.position > 0.1 && s.position < 1.
    });
    released(&previous);
    drop(player);
    released(&last);
}

#[test]
fn two_players_resolve_their_own_input_after_one_closes() {
    let options = PlayerOptions {
        width: 16,
        height: 16,
        muted: true,
        ..PlayerOptions::default()
    };
    let first = Player::from_bytes(clip(40), options.clone()).unwrap();
    let other = Player::from_bytes(clip(25), options).unwrap();
    wait(&first, |s| s.frames > 0 && (s.duration - 4.).abs() < 0.05);
    wait(&other, |s| s.frames > 0 && (s.duration - 2.5).abs() < 0.05);
    drop(first);
    other.pause(true).unwrap();
    wait(&other, |s| s.paused);
    other.seek(1.5).unwrap();
    wait(&other, |s| (s.position - 1.5).abs() < 0.11);
}
