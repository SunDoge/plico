#![cfg(all(
    feature = "output",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]

use plico_audio::{OUTPUT_RATE, Player, Sound, output::AudioOutput};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires a native output device; run against a virtual sink in CI"]
fn native_output_stops_and_resumes_the_same_player() {
    // Remain silent even if a developer explicitly runs this on real hardware.
    let sound = Sound::new(OUTPUT_RATE, 1, vec![0.; OUTPUT_RATE as usize * 20]).unwrap();
    let mut player = Player::from_sound(Arc::new(sound));
    player.play();
    let mut host = AudioOutput::open_default(vec![player]).unwrap();
    let position = |host: &AudioOutput| host.with_players(|p| p[0].mixed_position());
    assert_eq!(position(&host), Duration::ZERO);
    for turn in 0..2 {
        let before = position(&host);
        if turn == 0 {
            host.start().unwrap();
        } else {
            host.reopen_default().unwrap();
        }
        host.start().unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while position(&host) <= before {
            assert!(
                Instant::now() < deadline,
                "native callback never advanced the player"
            );
            thread::sleep(Duration::from_millis(2));
        }
        host.stop();
        let stopped = position(&host);
        thread::sleep(Duration::from_millis(20));
        assert_eq!(position(&host), stopped);
        let error = host.take_error();
        assert!(error.is_none(), "{error:?}");
    }
}
