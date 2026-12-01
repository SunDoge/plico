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

#[test]
#[ignore = "requires a native output device; run against a virtual sink in CI"]
fn native_device_closes_after_idle_and_wakes_for_another_play() {
    use plico_audio::output::OutputState;
    let sound = Sound::new(OUTPUT_RATE, 1, vec![0.; 960]).unwrap();
    let player = Player::from_sound(Arc::new(sound));
    let mut host = AudioOutput::open_default(vec![player]).unwrap();
    host.start().unwrap();
    assert_eq!(host.state(), OutputState::Idle);
    for _ in 0..2 {
        host.with_players(|players| players[0].play());
        let deadline = Instant::now() + Duration::from_secs(9);
        while host.with_players(|p| p[0].playing()) || host.state() != OutputState::Idle {
            assert!(
                Instant::now() < deadline,
                "{:?}, {:?}",
                host.state(),
                host.take_error()
            );
            thread::sleep(Duration::from_millis(4));
        }
        assert_eq!(
            host.with_players(|p| p[0].mixed_position()),
            Duration::from_millis(20)
        );
        let error = host.take_error();
        assert!(error.is_none(), "{error:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn missing_device_still_plays_to_eof() {
    use plico_audio::output::OutputState;
    // Give this child an empty ALSA device list without touching other tests.
    if std::env::var_os("ALSA_CONFIG_PATH").as_deref() != Some(std::ffi::OsStr::new("/dev/null")) {
        assert!(
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "missing_device_still_plays_to_eof"])
                .env("ALSA_CONFIG_PATH", "/dev/null")
                .status()
                .unwrap()
                .success()
        );
        return;
    }
    let sound = Sound::new(OUTPUT_RATE, 1, vec![0.; 2400]).unwrap();
    let mut player = Player::from_sound(Arc::new(sound));
    player.play();
    let mut host = AudioOutput::open_default(vec![player]).unwrap();
    host.start().unwrap();
    assert_eq!(host.state(), OutputState::SilentFallback);
    assert!(host.take_error().is_some());
    let deadline = Instant::now() + Duration::from_secs(1);
    while host.with_players(|p| p[0].playing()) {
        assert!(Instant::now() < deadline, "silent fallback stalled");
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        host.with_players(|p| p[0].position()),
        Duration::from_millis(50)
    );
    host.stop();
    assert_eq!(host.state(), OutputState::Stopped);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "changes the child process's ALSA configuration to test the real device retry"]
fn hotplug_reopens_default_after_initial_failure() {
    use plico_audio::output::OutputState;
    let Ok(config) = std::env::var("PLICO_TEST_HOTPLUG_CONFIG") else {
        let file =
            std::env::temp_dir().join(format!("plico-audio-hotplug-{}.conf", std::process::id()));
        // Omit the default PCM until after the worker enters silent fallback.
        std::fs::write(&file, "# No audio output\n").unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "hotplug_reopens_default_after_initial_failure",
            ])
            .env("ALSA_CONFIG_PATH", &file)
            .env("PLICO_TEST_HOTPLUG_CONFIG", &file)
            .status();
        std::fs::remove_file(file).unwrap();
        assert!(status.unwrap().success());
        return;
    };
    let mut player =
        Player::from_sound(Arc::new(Sound::new(OUTPUT_RATE, 1, vec![0.; 480]).unwrap()));
    player.set_loop(true);
    player.play();
    let mut host = AudioOutput::open_default(vec![player]).unwrap();
    host.start().unwrap();
    assert_eq!(host.state(), OutputState::SilentFallback);
    assert!(host.take_error().is_some());
    std::fs::write(config, "pcm.!default { type null }\n").unwrap();
    let deadline = Instant::now() + Duration::from_secs(6);
    while !matches!(host.state(), OutputState::Device { .. }) {
        assert!(
            Instant::now() < deadline,
            "device did not recover: {:?}",
            host.take_error()
        );
        thread::sleep(Duration::from_millis(25));
    }
    assert!(host.with_players(|p| p[0].playing()));
    host.stop();
}
