//! Streaming Symphonia adapter for MyGO's compressed audio families.
mod flac;

use crate::{Decoder, Error, Result};
use std::io::{self, Read, Seek, SeekFrom};
use symphonia::{
    core::{
        audio::{SampleBuffer, SignalSpec},
        codecs::{
            CODEC_TYPE_AAC, CODEC_TYPE_ALAC, CODEC_TYPE_FLAC, CodecParameters,
            Decoder as PacketDecoder,
        },
        errors::Error as CodecError,
        formats::{FormatOptions, FormatReader, SeekMode, SeekTo},
        io::{MediaSource, MediaSourceStream, ReadOnlySource},
    },
    default::{get_codecs, get_probe},
};

/// Interleaved f32 decoder for MP3, FLAC, Ogg/Vorbis, ADTS AAC and MP4 audio.
/// Files and byte cursors support exact backward seeks: restart the demuxer and
/// replay up to the requested frame, including the codec's overlap/bit reservoir.
/// Native FLAC can locate a nearby packet before decoding a distant seek.
pub struct CompressedDecoder {
    stream: Option<Stream>,
    spec: SignalSpec,
    position: u64,
    length: Option<u64>,
    seekable: bool,
    native_flac: bool,
    eof: bool,
}

struct Stream {
    format: Box<dyn FormatReader>,
    codec: Box<dyn PacketDecoder>,
    track: u32,
    samples: SampleBuffer<f32>,
    offset: usize,
}

impl CompressedDecoder {
    /// Probe compressed data by content. A file starts at byte zero.
    pub fn new(source: impl MediaSource + 'static) -> Result<Self> {
        let seekable = source.is_seekable();
        let (source, native_flac) = flac::for_playback(Box::new(source))?;
        let reader = MediaSourceStream::new(source, Default::default());
        let (stream, spec, length) = Stream::open(reader)?;
        Ok(Self {
            stream: Some(stream),
            position: 0,
            spec,
            length,
            seekable,
            native_flac,
            eof: false,
        })
    }

    /// Open a forward-only reader such as a streamed ADTS or fragmented MP4 source.
    /// Containers that keep required headers at the end may require a seekable source.
    pub fn from_reader(source: impl Read + Send + Sync + 'static) -> Result<Self> {
        Self::new(ReadOnlySource::new(source))
    }

    fn rewind(&mut self) -> Result<()> {
        let stream = self.stream.take().ok_or(Error::Invalid {
            reason: "compressed stream could not be reopened",
        })?;
        let mut reader = stream.format.into_inner();
        reader.seek(SeekFrom::Start(0))?;
        let (stream, spec, _) = Stream::open(reader)?;
        if spec != self.spec {
            return Err(Error::Invalid {
                reason: "audio format changed on rewind",
            });
        }
        self.stream = Some(stream);
        self.position = 0;
        self.eof = false;
        Ok(())
    }

    fn seek_flac_packet(&mut self, frame: u64) -> Result<()> {
        let stream = self.stream.as_mut().ok_or(Error::Invalid {
            reason: "compressed stream could not be reopened",
        })?;
        let seek = stream.format.seek(
            SeekMode::Accurate,
            SeekTo::TimeStamp {
                ts: frame,
                track_id: stream.track,
            },
        );
        match seek {
            Ok(packet) if packet.actual_ts <= frame && packet.track_id == stream.track => {
                stream.codec.reset();
                stream.offset = stream.samples.len();
                self.position = packet.actual_ts;
                self.eof = false;
                Ok(())
            }
            // A failed seek may have moved the reader. Restore the ordinary
            // replay path from byte zero rather than continuing at that offset.
            _ => self.rewind(),
        }
    }

    fn available(&mut self) -> Result<&mut Stream> {
        let stream = self.stream.as_mut().ok_or(Error::Invalid {
            reason: "compressed stream could not be reopened",
        })?;
        if !self.eof && stream.offset == stream.samples.len() && !stream.refill(self.spec)? {
            if self.length.is_some_and(|expected| expected > self.position) {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "compressed stream ended before its declared length",
                )
                .into());
            }
            self.eof = true;
            self.length = Some(self.position);
        }
        Ok(stream)
    }
}

fn supported_track(params: &CodecParameters) -> bool {
    // MyGO audio/aac accepts AAC-LC. Symphonia can unwrap explicit SBR/PS
    // configs as LC even though its decoder does not implement the extensions.
    let object_type = params
        .extra_data
        .as_deref()
        .and_then(|data| data.first())
        .map(|b| b >> 3);
    if params.codec == CODEC_TYPE_AAC && matches!(object_type, Some(5 | 29)) {
        return false;
    }
    get_codecs().get_codec(params.codec).is_some()
}

impl Stream {
    fn open(reader: MediaSourceStream) -> Result<(Self, SignalSpec, Option<u64>)> {
        let options = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let mut format = get_probe()
            .format(&Default::default(), reader, &options, &Default::default())
            .map_err(|error| match error {
                CodecError::Unsupported(_) => Error::UnknownFormat,
                other => codec_error(other),
            })?
            .format;
        let track = format
            .tracks()
            .iter()
            .find(|track| supported_track(&track.codec_params))
            .ok_or(Error::Invalid {
                reason: "no supported audio track",
            })?;
        let track_id = track.id;
        let params = track.codec_params.clone();
        let mut codec = get_codecs()
            .make(&params, &Default::default())
            .map_err(codec_error)?;
        // ADTS and some container descriptions omit a complete channel layout.
        // Ask the decoder for the real signal specification and retain that packet.
        let (spec, samples) = loop {
            let packet = format.next_packet().map_err(codec_error)?;
            if packet.track_id() != track_id {
                continue;
            }
            let audio = codec.decode(&packet).map_err(codec_error)?;
            let spec = *audio.spec();
            if spec.channels.is_empty() || spec.rate == 0 {
                return Err(Error::Invalid {
                    reason: "empty compressed audio format",
                });
            }
            if audio.frames() == 0 {
                continue;
            }
            let mut samples = SampleBuffer::new(audio.frames() as u64, spec);
            samples.copy_interleaved_ref(audio);
            break (spec, samples);
        };
        // Bitrate estimates, MP4 edit lists and fragmented movie durations do not
        // necessarily describe the number of PCM frames the decoder will emit.
        let length = params.n_frames.filter(|&n| {
            n != 0
                && matches!(params.codec, CODEC_TYPE_ALAC | CODEC_TYPE_FLAC)
                && params.time_base.is_some_and(|tb| {
                    u64::from(tb.numer) * u64::from(spec.rate) == u64::from(tb.denom)
                })
        });
        Ok((
            Self {
                format,
                codec,
                track: track_id,
                samples,
                offset: 0,
            },
            spec,
            length,
        ))
    }

    fn refill(&mut self, spec: SignalSpec) -> Result<bool> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(CodecError::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => {
                    return Ok(false);
                }
                Err(err) => return Err(codec_error(err)),
            };
            if packet.track_id() != self.track {
                continue;
            }
            let audio = self.codec.decode(&packet).map_err(codec_error)?;
            if *audio.spec() != spec {
                return Err(Error::Invalid {
                    reason: "compressed stream changed its channel layout or sample rate",
                });
            }
            if audio.frames() == 0 {
                continue;
            }
            if self.samples.capacity() / spec.channels.count() < audio.frames() {
                self.samples = SampleBuffer::new(audio.frames() as u64, spec);
            }
            self.samples.copy_interleaved_ref(audio);
            self.offset = 0;
            return Ok(true);
        }
    }
}

impl Decoder for CompressedDecoder {
    fn channels(&self) -> u16 {
        self.spec.channels.count() as u16
    }
    fn sample_rate(&self) -> u32 {
        self.spec.rate
    }
    fn frame_count(&self) -> Option<u64> {
        self.length
    }

    fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize> {
        let ch = self.spec.channels.count();
        let capacity = dst.len() - dst.len() % ch;
        if capacity == 0 {
            return Err(Error::Invalid {
                reason: "destination cannot hold a whole frame",
            });
        }
        let stream = self.available()?;
        let samples = &stream.samples.samples()[stream.offset..];
        let n = capacity.min(samples.len());
        dst[..n].copy_from_slice(&samples[..n]);
        stream.offset += n;
        self.position += (n / ch) as u64;
        Ok(n)
    }

    fn seek_frame(&mut self, frame: u64) -> Result<()> {
        if self.length.is_some_and(|n| frame > n) {
            return Err(Error::Invalid {
                reason: "seek out of range",
            });
        }
        // Nearby forward seeks can reuse buffered PCM. For a distant native
        // FLAC seek, bracket the packet by timestamp as MyGO does rather than
        // replaying all intervening packets. Other codecs preserve their
        // existing overlap, priming and container timestamp behavior.
        let replay_cost = if frame < self.position {
            frame
        } else {
            frame - self.position
        };
        if self.native_flac
            && self.length.is_some_and(|length| frame < length)
            && replay_cost >= u64::from(self.spec.rate)
        {
            self.seek_flac_packet(frame)?;
        } else if frame < self.position {
            if !self.seekable {
                return Err(Error::Invalid {
                    reason: "compressed stream cannot rewind",
                });
            }
            self.rewind()?;
        }
        let ch = self.spec.channels.count();
        while self.position < frame {
            let remaining = frame - self.position;
            let stream = self.available()?;
            let pending = (stream.samples.len() - stream.offset) / ch;
            if pending == 0 {
                return Err(Error::Invalid {
                    reason: "seek out of range",
                });
            }
            let skip = remaining.min(pending as u64);
            stream.offset += skip as usize * ch;
            self.position += skip;
        }
        Ok(())
    }
}

fn codec_error(error: CodecError) -> Error {
    match error {
        CodecError::IoError(error) => error.into(),
        error => io::Error::new(io::ErrorKind::InvalidData, error).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn flac_packet_seek_matches_the_sequential_samples() {
        let bytes = include_bytes!("../tests/codecs-fixtures/tone.flac");
        let mut reference = CompressedDecoder::new(Cursor::new(bytes)).unwrap();
        let mut decoder = CompressedDecoder::new(Cursor::new(bytes)).unwrap();
        assert!(decoder.native_flac);
        for frame in [6_031, 4_367, 7_600, 5_011] {
            decoder.seek_flac_packet(frame).unwrap();
            assert!(decoder.position > 0);
            decoder.seek_frame(frame).unwrap();
            reference.seek_frame(frame).unwrap();
            let mut expected = [0.; 16];
            let mut actual = [0.; 16];
            assert_eq!(
                reference.read_samples(&mut expected).unwrap(),
                expected.len()
            );
            assert_eq!(decoder.read_samples(&mut actual).unwrap(), actual.len());
            assert_eq!(actual, expected);
        }
    }

    #[test]
    #[ignore = "set PLICO_FLAC_BENCH_INPUT to a seekable native FLAC of at least 4 seconds"]
    fn benchmark_flac_seek() {
        use std::{hint::black_box, sync::Arc, time::Instant};

        let path = std::env::var_os("PLICO_FLAC_BENCH_INPUT").expect("benchmark input path");
        let bytes: Arc<[u8]> = std::fs::read(path).unwrap().into();
        let input = CompressedDecoder::new(Cursor::new(bytes.clone())).unwrap();
        let total = input.frame_count().expect("FLAC frame count");
        assert!(total >= 4 * u64::from(input.sample_rate()));
        let targets = [total * 9 / 10, total * 3 / 4, total / 3, total * 4 / 5];
        let mut timings = [[0.; 11]; 2];
        for run in 0..timings[0].len() {
            for native in [run % 2 != 0, run % 2 == 0] {
                let mut audio = CompressedDecoder::new(Cursor::new(bytes.clone())).unwrap();
                audio.native_flac = native;
                let mut samples = [0.; 64];
                let start = Instant::now();
                for frame in targets {
                    audio.seek_frame(black_box(frame)).unwrap();
                    assert!(audio.read_samples(&mut samples).unwrap() > 0);
                    black_box(&samples);
                }
                timings[usize::from(native)][run] = start.elapsed().as_secs_f64() * 1_000.;
            }
        }
        for (name, mut times) in ["replay", "packet seek"].into_iter().zip(timings) {
            times.sort_by(f64::total_cmp);
            eprintln!(
                "{name}: {:.3} ms per four seeks (median)",
                times[times.len() / 2]
            );
        }
    }
}
