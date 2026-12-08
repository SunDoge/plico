#![cfg(target_os = "macos")]
use plico::Color;
use plico_render::{Codec, Composition, Encoder, Sound, VideoOptions, video};
use plico_tree::widgets::column;
use std::{path::Path, process::Command, sync::Arc};

fn run(tool: &str, args: &[&str], path: &Path, rest: &[&str]) -> Vec<u8> {
    let output = Command::new(tool)
        .args(args)
        .arg(path)
        .args(rest)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{tool}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}
fn probe(path: &Path, stream: &str, entries: &str) -> String {
    String::from_utf8(run(
        "ffprobe",
        &[
            "-v",
            "error",
            "-select_streams",
            stream,
            "-show_entries",
            entries,
            "-of",
            "default=nk=1:nw=1",
        ],
        path,
        &[],
    ))
    .unwrap()
}

#[test]
#[ignore = "requires macOS Metal/AVFoundation and independent ffprobe/ffmpeg decoding"]
fn system_exports_h264_hevc_prores_hq_and_prores4444_with_frame_timing_and_audio() {
    let dir = tempfile::tempdir().unwrap();
    let tone = Arc::new(
        Sound::new(
            48_000,
            1,
            (0..48000)
                .map(|i| {
                    ((f64::from(i) * 440. * std::f64::consts::TAU / 48000.).sin() * 0.4) as f32
                })
                .collect(),
        )
        .unwrap(),
    );
    for (codec, tag, ext, alpha, audio) in [
        (Codec::H264, "avc1", "mp4", false, true),
        (Codec::Hevc, "hvc1", "mov", false, false),
        (Codec::ProRes, "apch", "mov", false, false),
        (Codec::ProRes4444, "ap4h", "mov", true, true),
    ] {
        let constant_rate = codec == Codec::Hevc;
        let mut comp = Composition::new(320, 192, 12, |cx, f| {
            if audio && f.index >= 6 {
                f.audio(&tone, Default::default());
            }
            column()
                .width_full()
                .height_full()
                .background(if f.index < 6 {
                    Color::rgba(255, 0, 0, if alpha { 128 } else { 255 })
                } else {
                    Color::rgba(0, 0, 255, 255)
                })
                .show(cx, |_| {});
        })
        .fps(30000. / 1001.)
        .transparent(alpha);
        let path = dir.path().join(format!("clip-{tag}.{ext}"));
        video(
            &mut comp,
            &path,
            VideoOptions {
                encoder: Encoder::System,
                codec,
                constant_rate,
                ffmpeg: Some(dir.path().join("missing-encoder")),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(probe(&path, "v:0", "stream=codec_tag_string").trim(), tag);
        let time = |i: u32| f64::from(i) * 1001. / 30000.;
        let pts = probe(&path, "v:0", "frame=best_effort_timestamp_time")
            .lines()
            .filter_map(|s| s.parse::<f64>().ok())
            .collect::<Vec<_>>();
        let expected: Vec<_> = if constant_rate {
            (0..12).collect()
        } else {
            vec![0, 6, 11]
        };
        assert_eq!(pts.len(), expected.len(), "{tag}: {pts:?}");
        for (actual, index) in pts.iter().zip(expected) {
            assert!((actual - time(index)).abs() < 0.00002, "{tag} pts {pts:?}");
        }
        let duration: f64 = probe(&path, "v:0", "stream=duration")
            .trim()
            .parse()
            .unwrap();
        assert!(
            (duration - time(12)).abs() < 0.0001,
            "{tag} duration {duration}"
        );
        let pix = run(
            "ffmpeg",
            &["-v", "error", "-i"],
            &path,
            &[
                "-map",
                "0:v:0",
                "-fps_mode",
                "passthrough",
                "-pix_fmt",
                "rgba",
                "-f",
                "rawvideo",
                "-",
            ],
        );
        assert_eq!(pix.len(), 320 * 192 * 4 * pts.len());
        assert!(pix[0] > 80 && pix[1] < 25 && pix[2] < 25);
        assert!(pix[(pts.len() - 1) * 320 * 192 * 4 + 2] > 210);
        if alpha {
            assert!(pix[3].abs_diff(128) < 5, "alpha {}", pix[3]);
        }
        if audio {
            assert_eq!(probe(&path, "a:0", "stream=codec_name").trim(), "aac");
            let pcm = run(
                "ffmpeg",
                &["-v", "error", "-i"],
                &path,
                &[
                    "-map", "0:a:0", "-ac", "1", "-ar", "48000", "-f", "f32le", "-",
                ],
            );
            let peak = |a: usize, b: usize| {
                pcm[4 * a..4 * b]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|v| f32::from_le_bytes(*v).abs())
                    .fold(0., f32::max)
            };
            assert!(peak(512, 6000) < 0.02);
            assert!(peak(11500, 17000) > 0.18);
        } else {
            assert!(probe(&path, "a:0", "stream=codec_name").trim().is_empty());
        }
    }
}
