use plico_render::{
    AudioOptions, Codec, Composition, FrameOptions, MotionBlur, Sound, VideoOptions, video,
};
use std::{f64::consts::TAU, path::Path, process::Command, sync::Arc, time::Duration};

fn probe(path: &Path) -> String {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_name,sample_rate,channels",
            "-of",
            "default=nw=1",
        ])
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
#[ignore = "requires wgpu, FFmpeg AAC/Opus encoders, and ffprobe"]
fn exports_aac_and_opus_with_sequence_local_audio_and_sample_timed_silence() {
    let dir = tempfile::tempdir().unwrap();
    let rate = 24_000;
    // Left and right carry different frequencies and amplitudes. Only source times 100–300 ms contain the tone.
    let sound = Arc::new(
        Sound::new(
            rate,
            2,
            (0..rate)
                .flat_map(|i| {
                    let t = f64::from(i) / f64::from(rate);
                    if !(0.1..0.3).contains(&t) {
                        [0.; 2]
                    } else {
                        [
                            (0.5 * (TAU * 440. * t).sin()) as f32,
                            (0.2 * (TAU * 880. * t).sin()) as f32,
                        ]
                    }
                })
                .collect(),
        )
        .unwrap(),
    );
    for (ext, codec, audio) in [("mp4", Codec::H264, "aac"), ("webm", Codec::Vp9, "opus")] {
        let path = dir.path().join(format!("audio.{ext}"));
        let mut comp = Composition::new(16, 16, 8, |ui, f| {
            f.sequence(ui, 2, 3, |_, local| {
                local.audio(
                    &sound,
                    AudioOptions {
                        start: Duration::from_millis(100),
                        ..Default::default()
                    },
                )
            });
        })
        .fps(10.)
        .motion_blur(MotionBlur {
            samples: 3,
            shutter_degrees: 180.,
        });
        video(
            &mut comp,
            &path,
            VideoOptions {
                codec,
                frames: FrameOptions {
                    from: 1,
                    to: Some(7),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .unwrap();
        let metadata = probe(&path);
        for property in [
            format!("codec_name={audio}"),
            "sample_rate=48000".into(),
            "channels=2".into(),
        ] {
            assert!(metadata.contains(&property), "{metadata}");
        }
        let decoded = Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(path)
            .args(["-map", "0:a:0", "-f", "f32le", "pipe:1"])
            .output()
            .unwrap();
        assert!(decoded.status.success());
        let samples: Vec<_> = decoded
            .stdout
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| f32::from_le_bytes(*p))
            .collect();
        assert!(
            (28800..=29824).contains(&(samples.len() / 2)),
            "{ext} {} frames",
            samples.len() / 2
        );
        let rms = |start: usize, c| {
            (samples.as_chunks::<2>().0[start..start + 1000]
                .iter()
                .map(|x: &[f32; 2]| x[c] * x[c])
                .sum::<f32>()
                / 1000.)
                .sqrt()
        };
        assert!(rms(1000, 0) < 0.003 && rms(16500, 0) < 0.003 && rms(22000, 0) < 0.003);
        assert!((0.31..0.4).contains(&rms(6100, 0)));
        assert!((0.11..0.18).contains(&rms(6100, 1)));
    }
}

#[test]
#[ignore = "requires wgpu and FFmpeg"]
fn undeclared_audio_omits_the_entire_stream() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("silent.mp4");
    let mut comp = Composition::new(16, 16, 2, |_, _| {});
    video(&mut comp, &path, VideoOptions::default()).unwrap();
    assert_eq!(probe(&path), "");
}

#[test]
fn file_and_memory_sound_inputs_share_the_pcm_decoder() {
    let source = Sound::new(22050, 1, vec![0., 0.5, -0.25]).unwrap();
    let mut wav = Vec::new();
    source.write_wav(&mut wav).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cue.wav");
    std::fs::write(&path, &wav).unwrap();
    let file = Sound::open(&path).unwrap();
    let memory = Sound::decode(wav).unwrap();
    assert_eq!(file.sample_rate(), 22050);
    assert_eq!(file.channels(), 1);
    assert_eq!(file.samples(), memory.samples());
    assert_eq!(file.duration(), source.duration());
}
