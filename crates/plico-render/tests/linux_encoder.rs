#![cfg(all(target_os = "linux", feature = "linux-gstreamer"))]

use plico_render::{Codec, Composition, Encoder, Error, Sound, VideoOptions, video};
use plico_tree::{Color, widgets::column};
use std::{path::Path, process::Command, sync::Arc};

fn run(program: &str, args: &[&str], path: &Path, rest: &[&str]) -> Vec<u8> {
    let out = Command::new(program)
        .args(args)
        .arg(path)
        .args(rest)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{program}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

#[test]
#[ignore = "requires wgpu, system GStreamer codecs and FFmpeg for independent decoding"]
fn system_encoders_write_real_video_and_audio_without_launching_ffmpeg() {
    let dir = tempfile::tempdir().unwrap();
    let sound = Arc::new(
        Sound::new(
            48_000,
            1,
            (0..48_000)
                .map(|i| {
                    (0.4 * (f64::from(i) * 440. * std::f64::consts::TAU / 48000.).sin()) as f32
                })
                .collect(),
        )
        .unwrap(),
    );
    for (codec, ext, width, has_audio, name) in [
        (Codec::H264, "mp4", 64, true, "h264"),
        (Codec::Hevc, "mov", 80, false, "hevc"),
        (Codec::Vp9, "webm", 72, true, "vp9"),
    ] {
        let path = dir.path().join(format!("sample ! 'quoted' .{ext}"));
        let mut comp = Composition::new(width, 64, 6, |ui, f| {
            if has_audio && f.index >= 2 {
                f.audio(&sound, Default::default());
            }
            column()
                .width_full()
                .height_full()
                .background(if f.index < 3 {
                    Color::rgba(220, 5, 15, 255)
                } else {
                    Color::rgba(10, 20, 230, 255)
                })
                .show(ui, |_| {});
        })
        .fps(30000. / 1001.);
        video(
            &mut comp,
            &path,
            VideoOptions {
                encoder: Encoder::System,
                codec,
                constant_rate: true,
                ffmpeg: Some(dir.path().join("no-ffmpeg")),
                ..Default::default()
            },
        )
        .unwrap();
        let probe = String::from_utf8(run(
            "ffprobe",
            &[
                "-v",
                "error",
                "-count_frames",
                "-show_entries",
                "stream=codec_name,nb_read_frames,avg_frame_rate,sample_rate,channels",
                "-of",
                "default=nw=1",
            ],
            &path,
            &[],
        ))
        .unwrap();
        for property in [
            format!("codec_name={name}"),
            "nb_read_frames=6".into(),
            "avg_frame_rate=30000/1001".into(),
        ] {
            assert!(probe.contains(&property), "{probe}");
        }
        let rgb = run(
            "ffmpeg",
            &["-v", "error", "-i"],
            &path,
            &[
                "-map", "0:v", "-threads", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-",
            ],
        );
        let index = (width as usize * 32 + 20) * 3;
        let last = index + 5 * width as usize * 64 * 3;
        assert!(rgb[index] > 180 && rgb[index + 2] < 60);
        assert!(rgb[last + 2] > 190 && rgb[last] < 60);
        if has_audio {
            for property in [
                "channels=2",
                "sample_rate=48000",
                if ext == "webm" {
                    "codec_name=opus"
                } else {
                    "codec_name=aac"
                },
            ] {
                assert!(probe.contains(property), "{probe}");
            }
            let pcm = run(
                "ffmpeg",
                &["-v", "error", "-i"],
                &path,
                &["-map", "0:a:0", "-f", "f32le", "-"],
            );
            let pcm: Vec<_> = pcm
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| f32::from_le_bytes(*p))
                .collect();
            let peak = |range: std::ops::Range<usize>| {
                pcm[range].iter().copied().map(f32::abs).fold(0., f32::max)
            };
            assert!(peak(1200..3000) < 0.008);
            assert!(peak(11000..13000) > 0.23);
        } else {
            assert!(!probe.contains("channels="));
        }
    }
}

#[test]
fn reports_unavailable_encoder_with_an_empty_real_gstreamer_registry() {
    const CHILD: &str = "RUST_TEST_GST_EMPTY_PLUGIN_REGISTRY";
    if std::env::var_os(CHILD).is_none() {
        let empty = tempfile::tempdir().unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "reports_unavailable_encoder_with_an_empty_real_gstreamer_registry",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("GST_PLUGIN_SYSTEM_PATH_1_0", empty.path())
            .env("GST_PLUGIN_PATH_1_0", empty.path())
            .env("GST_REGISTRY_1_0", empty.path().join("registry.bin"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.mp4");
    std::fs::write(&path, b"old data").unwrap();
    let mut comp = Composition::new(64, 64, 1, |_, _| panic!("rendered before testing encoder"));
    let err = video(
        &mut comp,
        &path,
        VideoOptions {
            encoder: Encoder::System,
            overwrite: true,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(
        matches!(&err,Error::UnsupportedEncoder{message} if message.contains("x264enc") && message.contains("openh264enc")),
        "{err}"
    );
    assert_eq!(std::fs::read(path).unwrap(), b"old data");
}

#[test]
fn alpha_and_prores_require_an_encoder_that_preserves_them() {
    let dir = tempfile::tempdir().unwrap();
    for (file, codec) in [
        ("alpha.webm", Codec::Vp9),
        ("opaque.mov", Codec::ProRes),
        ("alpha.mov", Codec::ProRes4444),
    ] {
        let path = dir.path().join(file);
        let mut comp =
            Composition::new(64, 64, 1, |_, _| panic!("drew unsupported format")).transparent(true);
        let err = video(
            &mut comp,
            &path,
            VideoOptions {
                encoder: Encoder::System,
                codec,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(matches!(err, Error::UnsupportedEncoder { .. }));
        assert!(!path.exists());
    }
}

#[test]
#[ignore = "requires wgpu, GStreamer H.264 encoding and ffprobe"]
fn held_frames_preserve_real_presentation_times_and_trailing_duration() {
    let dir = tempfile::tempdir().unwrap();
    for samples in [1, 3] {
        for constant_rate in [false, true] {
            let path = dir
                .path()
                .join(format!("held-{samples}-{constant_rate}.mp4"));
            let mut comp = Composition::new(160, 96, 30, |ui, f| {
                let time = f.exact();
                let x = time.min(9.) + (time - 19.).clamp(0., 5.);
                column()
                    .width(16.)
                    .height(16.)
                    .translate((4. * x) as f32, 0.)
                    .background(Color::rgba(0, 0, 255, 255))
                    .show(ui, |_| {});
            })
            .fps(30.)
            .motion_blur(plico_render::MotionBlur {
                samples,
                ..Default::default()
            });
            video(
                &mut comp,
                &path,
                VideoOptions {
                    encoder: Encoder::System,
                    constant_rate,
                    ..Default::default()
                },
            )
            .unwrap();
            let probe = |entries: &str| {
                String::from_utf8(run(
                    "ffprobe",
                    &[
                        "-v",
                        "error",
                        "-select_streams",
                        "v:0",
                        "-show_entries",
                        entries,
                        "-of",
                        "default=nw=1:nk=1",
                    ],
                    &path,
                    &[],
                ))
                .unwrap()
            };
            let pts: Vec<f64> = probe("frame=best_effort_timestamp_time")
                .lines()
                .filter(|l| !l.is_empty())
                .map(|l| l.parse().unwrap())
                .collect();
            let expected: Vec<_> = (0..30)
                .filter(|i| constant_rate || *i <= 9 || *i >= 20 || samples == 3 && *i == 10)
                .collect();
            assert_eq!(
                pts.len(),
                expected.len(),
                "samples={samples} constant_rate={constant_rate} {pts:?}"
            );
            for (t, i) in pts.iter().zip(expected) {
                assert!((t - f64::from(i) / 30.).abs() < 0.00001, "{t} at frame {i}");
            }
            let duration: f64 = probe("stream=duration").trim().parse().unwrap();
            assert!((duration - 1.).abs() < 0.00001, "end={duration}");
        }
    }
}
