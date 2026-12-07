//! Exercise the public encoder using the real container and decoded picture.
use plico_render::{Codec, Composition, VideoOptions, video};
use plico_tree::{Color, widgets::column};
use std::process::Command;

#[test]
fn invalid_codec_container_pairs_and_subsampled_dimensions_fail_before_drawing() {
    let dir = tempfile::tempdir().unwrap();
    for (name, codec, width) in [
        ("prores.mp4", Codec::ProRes, 32),
        ("alpha.mp4", Codec::ProRes4444, 32),
        ("vp9.mov", Codec::Vp9, 32),
        ("h264.webm", Codec::H264, 32),
        ("odd.mp4", Codec::Hevc, 31),
    ] {
        let path = dir.path().join(name);
        let mut comp = Composition::new(width, 32, 1, |_, _| panic!("invalid format rendered"));
        assert!(
            video(
                &mut comp,
                &path,
                VideoOptions {
                    codec,
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert!(!path.exists());
    }
}

#[test]
#[ignore = "requires wgpu and FFmpeg with x264, x265, prores_ks and libvpx"]
fn exports_the_codec_matrix_and_preserves_straight_alpha() {
    let dir = tempfile::tempdir().unwrap();
    for (name, codec, expected, alpha, width) in [
        ("default.MOV", Codec::Auto, "h264", false, 64usize),
        ("default.webm", Codec::Auto, "vp9", true, 64),
        ("hevc.mp4", Codec::Hevc, "hevc", false, 64),
        ("hevc.mov", Codec::Hevc, "hevc", false, 64),
        ("edit.mov", Codec::ProRes, "prores", false, 65),
        ("alpha.mov", Codec::ProRes4444, "prores", true, 65),
    ] {
        let mut comp = Composition::new(width as u32, 64, 1, |cx, _| {
            column()
                .width(32.)
                .height(64.)
                .background(Color::rgba(210, 64, 24, 128))
                .show(cx, |_| {});
        })
        .transparent(true);
        let path = dir.path().join(name);
        video(
            &mut comp,
            &path,
            VideoOptions {
                codec,
                ..Default::default()
            },
        )
        .unwrap();
        let meta = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=codec_name",
                "-of",
                "csv=p=0",
            ])
            .arg(&path)
            .output()
            .unwrap();
        assert!(meta.status.success());
        assert_eq!(
            String::from_utf8(meta.stdout).unwrap().trim(),
            expected,
            "{name}"
        );
        let mut decoder = Command::new("ffmpeg");
        decoder.args(["-loglevel", "error"]);
        if expected == "vp9" {
            decoder.args(["-c:v", "libvpx-vp9"]);
        }
        let output = decoder
            .arg("-i")
            .arg(&path)
            .args([
                "-frames:v",
                "1",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "pipe:1",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.stdout.len(), width * 64 * 4);
        let sample = |x: usize| &output.stdout[(32 * width + x) * 4..(32 * width + x) * 4 + 4];
        let solid = sample(16);
        let clear = sample(48);
        if alpha {
            assert!(
                solid[0].abs_diff(210) < 12 && solid[3].abs_diff(128) < 6 && clear[3] < 5,
                "{name}: {solid:?} {clear:?}"
            );
        } else {
            assert!(
                solid[0].abs_diff(105) < 12 && solid[3] == 255 && clear[0] < 7,
                "{name}: {solid:?} {clear:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires wgpu and FFmpeg with x264"]
fn publication_respects_a_concurrent_writer_after_the_last_frame() {
    use plico_render::{Error, FrameOptions};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("publish.mp4");
    for overwrite in [false, true] {
        let other_writer = path.clone();
        let result = video(
            &mut Composition::new(32, 32, 1, |_, _| {}),
            &path,
            VideoOptions {
                overwrite,
                frames: FrameOptions {
                    progress: Some(Box::new(move |_| {
                        std::fs::write(&other_writer, b"other writer").unwrap();
                    })),
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        let contents = std::fs::read(&path).unwrap();
        if overwrite {
            result.unwrap();
            assert_eq!(&contents[4..8], b"ftyp");
        } else {
            assert!(
                matches!(result, Err(Error::OutputExists { path: existing }) if existing == path)
            );
            assert_eq!(contents, b"other writer");
        }
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }
}

#[test]
#[cfg(not(any(
    windows,
    target_os = "macos",
    all(target_os = "linux", feature = "linux-gstreamer")
)))]
fn system_encoder_is_explicitly_unavailable_in_ffmpeg_only_builds() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.mp4");
    let mut comp = Composition::new(32, 32, 1, |_, _| panic!("drew without a system encoder"));
    let result = video(
        &mut comp,
        &path,
        VideoOptions {
            encoder: plico_render::Encoder::System,
            ..Default::default()
        },
    );
    assert!(matches!(
        result,
        Err(plico_render::Error::UnsupportedEncoder { .. })
    ));
    assert!(!path.exists());
}

#[test]
fn invalid_ranges_fail_before_opening_either_encoder_or_creating_directories() {
    use plico_render::{Encoder, Error, FrameOptions};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("absent/output.mp4");
    for encoder in [Encoder::Ffmpeg, Encoder::System] {
        for (from, to) in [(2, None), (1, Some(1)), (0, Some(3))] {
            let result = video(
                &mut Composition::new(64, 64, 2, |_, _| panic!("invalid range rendered")),
                &path,
                VideoOptions {
                    encoder,
                    ffmpeg: Some(dir.path().join("missing-encoder")),
                    frames: FrameOptions {
                        from,
                        to,
                        ..Default::default()
                    },
                    ..Default::default()
                },
            );
            assert!(matches!(result, Err(Error::InvalidRange { .. })));
            assert!(!path.parent().unwrap().exists());
        }
    }
}

#[test]
fn cancellation_during_preroll_skips_remaining_frames_and_the_output_sink() {
    use plico_render::{Cancellation, Error, FrameOptions, frames};
    let token = Cancellation::default();
    let mut seen = Vec::new();
    let mut comp = Composition::new(32, 32, 20, |_, frame| {
        seen.push(frame.index);
        if frame.index == 2 {
            token.cancel();
        }
    });
    let result = frames(
        &mut comp,
        FrameOptions {
            from: 15,
            cancellation: token.clone(),
            ..Default::default()
        },
        |_, _| panic!("cancelled preroll produced a frame"),
    );
    assert!(matches!(result, Err(Error::Cancelled)));
    seen.dedup();
    assert_eq!(seen, [0, 1, 2]);
}

#[test]
#[ignore = "requires wgpu and FFmpeg with x264"]
fn cancelling_after_the_last_frame_preserves_the_previous_video() {
    use plico_render::{Cancellation, Error, FrameOptions};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("previous.mp4");
    std::fs::write(&path, b"original video").unwrap();
    let token = Cancellation::default();
    let mut comp = Composition::new(64, 64, 1, |_, _| {});
    let result = video(
        &mut comp,
        &path,
        VideoOptions {
            frames: FrameOptions {
                cancellation: token.clone(),
                progress: Some(Box::new(move |p| {
                    assert_eq!(p.done, p.frames);
                    token.cancel();
                })),
                ..Default::default()
            },
            overwrite: true,
            ..Default::default()
        },
    );
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(std::fs::read(path).unwrap(), b"original video");
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}
