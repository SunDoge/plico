use plico_audio::{Decoder, Peak, Sound, WavDecoder, read_peaks};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

fn wav(tag: u16, bits: u16, channels: u16, data: &[u8], size: u32, extensible: bool) -> Vec<u8> {
    let mut bytes = b"RIFF\0\0\0\0WAVEJUNK\x01\0\0\0!?fmt ".to_vec();
    let len = if extensible { 40u32 } else { 16 };
    bytes.extend(len.to_le_bytes());
    let mut fmt = vec![0; len as usize];
    fmt[..2].copy_from_slice(&(if extensible { 0xfffe } else { tag }).to_le_bytes());
    fmt[2..4].copy_from_slice(&channels.to_le_bytes());
    fmt[4..8].copy_from_slice(&8000u32.to_le_bytes());
    fmt[14..16].copy_from_slice(&bits.to_le_bytes());
    if extensible {
        fmt[24..26].copy_from_slice(&tag.to_le_bytes());
    }
    bytes.extend(fmt);
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    bytes.extend(data);
    let riff = bytes.len() as u32 - 8;
    bytes[4..8].copy_from_slice(&riff.to_le_bytes());
    bytes
}

#[test]
fn integer_float_padding_substream_offsets_and_seeking() {
    for (tag, bits, data) in [
        (1, 8, vec![0, 192]),
        (1, 16, vec![0, 128, 0, 64]),
        (1, 24, vec![0, 0, 128, 0, 0, 64]),
        (1, 32, vec![0, 0, 0, 128, 0, 0, 0, 64]),
        (
            3,
            32,
            [-1f32, 0.5]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect(),
        ),
        (
            3,
            64,
            [-1f64, 0.5]
                .into_iter()
                .flat_map(f64::to_le_bytes)
                .collect(),
        ),
    ] {
        for ext in [false, true] {
            let mut buf = vec![0; 17];
            buf.extend(wav(tag, bits, 1, &data, data.len() as u32, ext));
            buf.extend_from_slice(b"trailing metadata");
            let mut source = Cursor::new(buf);
            source.set_position(17);
            let mut d = WavDecoder::new(source).unwrap();
            assert_eq!(d.frame_count(), Some(2));
            let s = Sound::read(&mut d).unwrap();
            assert_eq!(s.samples(), &[-1., 0.5]);
            assert_eq!(s.duration().as_micros(), 250);
            d.seek_frame(1).unwrap();
            assert!(d.seek_frame(3).is_err());
            assert_eq!(Sound::read(&mut d).unwrap().samples(), &[0.5]);
        }
    }
}

#[test]
#[ignore = "release benchmark"]
fn profile_wav_pcm_read() {
    use std::{hint::black_box, time::Instant};

    let frames = 48_000 * 60;
    for bits in [16u16, 24, 32] {
        let width = usize::from(bits / 8);
        let mut payload = Vec::with_capacity(frames * 2 * width);
        for index in 0..frames * 2 {
            let sample = (index as u32).wrapping_mul(0x9e37_79b9);
            payload.extend_from_slice(&sample.to_le_bytes()[..width]);
        }
        let clip = wav(1, bits, 2, &payload, payload.len() as u32, false);
        let mut samples = [0.; 4096];
        let mut durations = Vec::with_capacity(24);
        for iteration in 0..28 {
            let mut decoder = WavDecoder::new(Cursor::new(&clip)).unwrap();
            let mut count = 0;
            let start = Instant::now();
            loop {
                let decoded = decoder.read_samples(&mut samples).unwrap();
                if decoded == 0 {
                    break;
                }
                black_box(&samples[..decoded]);
                count += decoded;
            }
            let elapsed = start.elapsed();
            assert_eq!(count, frames * 2);
            if iteration >= 4 {
                durations.push(elapsed);
            }
        }
        durations.sort_unstable();
        eprintln!(
            "{bits}-bit stereo WAVE: p50 {:?}, p95 {:?}",
            durations[12], durations[22]
        );
    }
}

#[test]
fn streaming_length_and_partial_frame_do_not_leak_a_channel() {
    for len in [0, u32::MAX] {
        let data = [0u8, 128, 255, 128, 0, 255, 42];
        let mut d = WavDecoder::new(Cursor::new(wav(1, 8, 3, &data, len, false))).unwrap();
        assert_eq!(d.frame_count(), None);
        assert_eq!(d.channels(), 3);
        let s = Sound::read(&mut d).unwrap();
        assert_eq!(s.samples(), &[-1., 0., 0., -1.]);
        d.seek_frame(0).unwrap();
        assert_eq!(
            read_peaks(&mut d, 2).unwrap(),
            (vec![Peak { min: -1., max: 0. }], 2)
        );
    }
}

#[test]
fn pcm_export_handles_short_writes_clips_and_rounds_without_wrapping() {
    #[derive(Default)]
    struct SmallWrites(Vec<u8>);
    impl Write for SmallWrites {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let n = bytes.len().min(3);
            self.0.extend_from_slice(&bytes[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let s = Sound::new(
        44100,
        2,
        vec![f32::NAN, f32::INFINITY, -2., 0.5 / 32768., 0.7],
    )
    .unwrap();
    let mut out = SmallWrites::default();
    s.write_wav(&mut out).unwrap();
    assert_eq!(out.0.len(), 52);
    assert_eq!(&out.0[44..], &[0, 0, 255, 127, 0, 128, 1, 0]);
    let d = WavDecoder::new(Cursor::new(out.0)).unwrap();
    assert_eq!(
        (d.sample_rate(), d.channels(), d.frame_count()),
        (44100, 2, Some(2))
    );
}

#[test]
fn input_validation_and_read_errors() {
    for (tag, bits, ch) in [(1, 12, 1), (3, 24, 2), (2, 16, 1), (1, 8, 0)] {
        assert!(WavDecoder::new(Cursor::new(wav(tag, bits, ch, &[0; 8], 8, false))).is_err());
    }
    let mut source = wav(1, 16, 1, &[0; 8], 8, false);
    source[0] = 0;
    assert!(WavDecoder::new(Cursor::new(source)).is_err());
    struct Failing {
        reader: Cursor<Vec<u8>>,
        fail_at: u64,
    }
    impl Read for Failing {
        fn read(&mut self, dst: &mut [u8]) -> std::io::Result<usize> {
            let left = self.fail_at.saturating_sub(self.reader.position()) as usize;
            if left == 0 {
                return Err(std::io::Error::other("disk gone"));
            }
            let size = left.min(dst.len());
            self.reader.read(&mut dst[..size])
        }
    }
    impl Seek for Failing {
        fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
            self.reader.seek(pos)
        }
    }
    let bytes = wav(1, 16, 1, &[0; 8], 8, false);
    let fail_at = bytes.len() as u64 - 4;
    let mut d = WavDecoder::new(Failing {
        reader: Cursor::new(bytes),
        fail_at,
    })
    .unwrap();
    assert!(
        Sound::read(&mut d)
            .err()
            .unwrap()
            .to_string()
            .contains("disk gone")
    );
}

#[test]
fn peaks_cross_decode_batches_and_cursor_starts_independently() {
    let mut samples = vec![0.5; 4105];
    samples[4096] = f32::NEG_INFINITY;
    samples[4100] = f32::NAN;
    let s = Sound::new(8000, 1, samples).unwrap();
    let mut d = s.decoder();
    d.seek_frame(1).unwrap();
    assert_eq!(
        read_peaks(&mut d, 4097).unwrap(),
        (
            vec![Peak { min: -1., max: 0.5 }, Peak { min: 0., max: 0.5 }],
            4104
        )
    );
    assert_eq!(s.decoder().frame_count(), Some(4105));
    assert!(read_peaks(&mut d, 0).is_err());
}

#[test]
fn format_probe_reads_pcm_at_current_offset() {
    let mut data = b"prefix".to_vec();
    data.extend(wav(1, 8, 1, &[128, 192], 2, false));
    let mut reader = Cursor::new(data);
    reader.set_position(6);
    let mut d = plico_audio::open_decoder(reader).unwrap();
    assert_eq!(Sound::read(d.as_mut()).unwrap().samples(), &[0., 0.5]);
}

#[cfg(feature = "codecs")]
#[test]
fn format_probe_preserves_offset_on_compressed_rewind() {
    let mut data = b"prefix".to_vec();
    data.extend_from_slice(include_bytes!("codecs-fixtures/tone.flac"));
    let mut reader = Cursor::new(data);
    reader.set_position(6);
    let mut d = plico_audio::open_decoder(reader).unwrap();
    let mut first = [0.; 100];
    assert_eq!(d.read_samples(&mut first).unwrap(), first.len());
    d.seek_frame(0).unwrap();
    let mut again = first.map(|_| f32::NAN);
    assert_eq!(d.read_samples(&mut again).unwrap(), again.len());
    assert_eq!(first, again);
}
