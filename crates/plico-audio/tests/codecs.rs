#![cfg(feature = "codecs")]
use plico_audio::{CompressedDecoder, Decoder};
use std::io::Cursor;

fn check(bytes: &'static [u8], lossless: bool) {
    let mut audio = CompressedDecoder::new(Cursor::new(bytes)).unwrap();
    assert_eq!((audio.channels(), audio.sample_rate()), (2, 32_000));
    assert!(audio.read_samples(&mut [0.]).is_err());
    let advertised = audio.frame_count();
    let mut pcm = Vec::new();
    let mut block = [f32::NAN; 4097];
    loop {
        let n = audio.read_samples(&mut block).unwrap();
        if n == 0 {
            break;
        }
        assert!(n.is_multiple_of(2) && n <= 4096);
        assert!(block[4096].is_nan());
        pcm.extend_from_slice(&block[..n]);
    }
    let frames = pcm.len() as u64 / 2;
    assert!((7500..=10240).contains(&frames), "{frames}");
    if lossless {
        assert_eq!(frames, 7680);
    }
    if let Some(count) = advertised {
        assert_eq!(count, frames);
    }
    assert_eq!(audio.frame_count(), Some(frames));
    assert_eq!(audio.read_samples(&mut block).unwrap(), 0);

    // The independently generated left/right tones have distinct frequency and gain.
    let middle = &pcm[6000..12400];
    for (ch, expected_crossings, amplitude) in [(0, 70, 0.45), (1, 160, 0.12)] {
        let channel: Vec<_> = middle.iter().skip(ch).step_by(2).copied().collect();
        let crossings = channel
            .windows(2)
            .filter(|pair| (pair[0] < 0.) != (pair[1] < 0.))
            .count();
        assert!(crossings.abs_diff(expected_crossings) <= 3, "{crossings}");
        let peak = channel.iter().fold(0.0f32, |max, x| max.max(x.abs()));
        assert!((peak - amplitude).abs() < 0.06, "{peak}");
    }
    for frame in [1, 1031, 511, 0, frames - 1] {
        audio.seek_frame(frame).unwrap();
        let n = audio.read_samples(&mut block[..17]).unwrap();
        let start = 2 * frame as usize;
        assert!(n > 0);
        assert_eq!(&block[..n], &pcm[start..start + n]);
    }
    audio.seek_frame(frames).unwrap();
    assert_eq!(audio.read_samples(&mut block).unwrap(), 0);
    assert!(audio.seek_frame(frames + 1).is_err());
}

macro_rules! fixture {
    ($test:ident, $name:literal, $lossless:literal) => {
        #[test]
        fn $test() {
            check(
                include_bytes!(concat!("codecs-fixtures/", $name)),
                $lossless,
            )
        }
    };
}
fixture!(mp3, "tone.mp3", false);
fixture!(native_flac, "tone.flac", true);
fixture!(vorbis, "tone.ogg", false);
fixture!(adts_aac, "tone.aac", false);
fixture!(mp4_aac, "tone.m4a", false);
fixture!(fragmented_mp4_aac, "fragmented.m4a", false);
fixture!(mp4_flac, "flac.mp4", true);
fixture!(mp4_alac, "lossless.m4a", true);

#[test]
fn invalid_header_is_reported() {
    assert!(CompressedDecoder::new(Cursor::new(b"not compressed audio")).is_err());
}

#[test]
fn forward_only_readers_preserve_their_position_after_an_unsupported_rewind() {
    for bytes in [
        &include_bytes!("codecs-fixtures/tone.aac")[..],
        &include_bytes!("codecs-fixtures/fragmented.m4a")[..],
    ] {
        let mut source = CompressedDecoder::from_reader(bytes).unwrap();
        let mut reference = CompressedDecoder::new(Cursor::new(bytes)).unwrap();
        source.seek_frame(1300).unwrap();
        reference.seek_frame(1300).unwrap();
        assert!(source.seek_frame(4).is_err());
        let mut expected = [0.; 2];
        let mut actual = [0.; 2];
        reference.read_samples(&mut expected).unwrap();
        source.read_samples(&mut actual).unwrap();
        assert_eq!(actual, expected);
    }
}

#[test]
fn truncated_lossless_audio_returns_completed_frames_then_an_error() {
    let bytes = include_bytes!("codecs-fixtures/tone.flac");
    let mut source = CompressedDecoder::new(Cursor::new(&bytes[..bytes.len() - 150])).unwrap();
    let mut block = [0.; 1024];
    assert!(source.read_samples(&mut block).unwrap() > 0);
    while let Ok(n) = source.read_samples(&mut block) {
        assert_ne!(n, 0, "truncated audio reported a clean EOF");
    }
}
