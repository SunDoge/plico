//! Play a quiet half-second A4 through the default desktop audio device.
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use plico_audio::{OUTPUT_RATE, Player, Sound, output::AudioOutput};
    use std::{f32::consts::TAU, sync::Arc, thread, time::Duration};

    let samples = (0..OUTPUT_RATE / 2)
        .map(|i| {
            let time = i as f32 / OUTPUT_RATE as f32;
            let envelope = (time.min(0.5 - time) * 100.).min(1.);
            0.1 * envelope * (TAU * 440. * time).sin()
        })
        .collect();
    let mut player = Player::from_sound(Arc::new(Sound::new(OUTPUT_RATE, 1, samples)?));
    player.play();
    let mut output = AudioOutput::open_default(vec![player])?;
    output.start()?;
    // Allow the last block to drain through the host's output buffer.
    thread::sleep(Duration::from_secs(1));
    output.stop();
    if let Some(error) = output.take_error() {
        return Err(error.into());
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn main() {
    eprintln!("play-tone requires a desktop audio host");
}
