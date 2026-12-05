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

#[test]
fn surround_flac_preserves_channel_order_and_plays_the_front_pair() {
    use plico_audio::{Peak, Sound, open_decoder, read_peaks};

    let bytes = include_bytes!("codecs-fixtures/surround.flac");
    let mut decoder = open_decoder(Cursor::new(bytes.as_slice())).unwrap();
    assert_eq!((decoder.sample_rate(), decoder.channels()), (48_000, 6));
    assert_eq!(decoder.frame_count(), Some(5760));
    decoder.seek_frame(5100).unwrap();
    let mut one_frame = [f32::NAN; 7];
    assert_eq!(decoder.read_samples(&mut one_frame).unwrap(), 6);
    assert_eq!(one_frame[..6], [0.25, -0.125, 0.5, -0.5, 0.75, -0.75]);
    assert!(one_frame[6].is_nan());

    decoder.seek_frame(0).unwrap();
    let sound = Sound::read(&mut decoder).unwrap();
    assert_eq!(sound.channels(), 2);
    assert_eq!(sound.samples().len(), 5760 * 2);
    assert!(
        sound
            .samples()
            .as_chunks::<2>()
            .0
            .iter()
            .all(|s| *s == [0.25, -0.125])
    );

    decoder.seek_frame(0).unwrap();
    let (peaks, count) = read_peaks(&mut decoder, 4096).unwrap();
    assert_eq!(count, 5760);
    assert_eq!(
        peaks,
        [Peak {
            min: -0.125,
            max: 0.25
        }; 2]
    );
}

#[test]
fn explicitly_signaled_he_aac_tracks_do_not_open_as_low_complexity_audio() {
    // MyGO audio/aac.TestHEAAC checks the MP4 AudioSpecificConfig before
    // decoding. Use the same descriptor in an otherwise readable container.
    for profile in [5, 29] {
        let mut mp4 = include_bytes!("codecs-fixtures/tone.m4a").to_vec();
        let offset = mp4
            .windows(5)
            .position(|w| w == [0x12, 0x90, 0x56, 0xe5, 0])
            .unwrap();
        mp4[offset..offset + 5].copy_from_slice(&[profile << 3 | 3, 0x12, 0x08, 0, 0]);
        assert!(
            CompressedDecoder::new(Cursor::new(mp4)).is_err(),
            "AAC profile {profile}"
        );
    }
}

#[test]
fn native_flac_skips_large_metadata_bodies_and_rewind_preserves_pcm() {
    use std::{
        io::{self, Read, Seek, SeekFrom},
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };
    use symphonia::core::io::MediaSource;

    struct Counted {
        cursor: Cursor<Vec<u8>>,
        bytes_read: Arc<AtomicUsize>,
    }

    impl Read for Counted {
        fn read(&mut self, destination: &mut [u8]) -> io::Result<usize> {
            let count = self.cursor.read(destination)?;
            self.bytes_read.fetch_add(count, Ordering::Relaxed);
            Ok(count)
        }
    }

    impl Seek for Counted {
        fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
            self.cursor.seek(position)
        }
    }

    impl MediaSource for Counted {
        fn is_seekable(&self) -> bool {
            true
        }
        fn byte_len(&self) -> Option<u64> {
            Some(self.cursor.get_ref().len() as u64)
        }
    }

    let original = include_bytes!("codecs-fixtures/tone.flac");
    let mut data = original[..42].to_vec();
    let last = data[4] & 0x80;
    data[4] &= !0x80;
    data.extend_from_slice(&[last | 1, 8, 0, 0]); // 512 KiB of padding.
    data.resize(data.len() + 512 * 1024, 0);
    data.extend_from_slice(&original[42..]);
    let mut tagged = b"ID3\x04\0\0\0\x40\0\0".to_vec(); // 1 MiB of ID3 padding.
    tagged.resize(10 + 1024 * 1024, 0);
    tagged.extend_from_slice(&data);

    let mut reference = CompressedDecoder::new(Cursor::new(original)).unwrap();
    let mut expected = [0.; 32];
    reference.read_samples(&mut expected).unwrap();
    for (label, bytes) in [("FLAC", data), ("ID3 + FLAC", tagged)] {
        let bytes_read = Arc::new(AtomicUsize::new(0));
        let mut audio = CompressedDecoder::new(Counted {
            cursor: Cursor::new(bytes),
            bytes_read: bytes_read.clone(),
        })
        .unwrap();
        let mut first = [0.; 32];
        assert_eq!(audio.read_samples(&mut first).unwrap(), first.len());
        assert_eq!(first, expected);
        audio.seek_frame(0).unwrap();
        assert_eq!(audio.read_samples(&mut first).unwrap(), first.len());
        assert_eq!(first, expected);
        let read = bytes_read.load(Ordering::Relaxed);
        eprintln!("{label}: {read} bytes read for open, playback and rewind");
        assert!(read < 64 * 1024);
    }
}
