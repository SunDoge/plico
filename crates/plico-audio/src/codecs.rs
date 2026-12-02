//! Streaming Symphonia adapter for MyGO's compressed audio families.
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
        formats::{FormatOptions, FormatReader},
        io::{MediaSource, MediaSourceStream, ReadOnlySource},
    },
    default::{get_codecs, get_probe},
};

/// Interleaved f32 decoder for MP3, FLAC, Ogg/Vorbis, ADTS AAC and MP4 audio.
/// Files and byte cursors support exact backward seeks: restart the demuxer and
/// replay up to the requested frame, including the codec's overlap/bit reservoir.
/// Forward seeks use pending decoded samples and never rewind.
pub struct CompressedDecoder {
    stream: Option<Stream>,
    spec: SignalSpec,
    position: u64,
    length: Option<u64>,
    seekable: bool,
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
        let reader = MediaSourceStream::new(Box::new(source), Default::default());
        let (stream, spec, length) = Stream::open(reader)?;
        Ok(Self {
            stream: Some(stream),
            position: 0,
            spec,
            length,
            seekable,
            eof: false,
        })
    }

    /// Open a forward-only reader such as a streamed ADTS or fragmented MP4 source.
    /// Containers that keep required headers at the end may require a seekable source.
    pub fn from_reader(source: impl Read + Send + Sync + 'static) -> Result<Self> {
        Self::new(ReadOnlySource::new(source))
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
        if frame < self.position {
            if !self.seekable {
                return Err(Error::Invalid {
                    reason: "compressed stream cannot rewind",
                });
            }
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
