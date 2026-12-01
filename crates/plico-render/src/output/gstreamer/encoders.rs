// Ordered hardware/software candidates and encoder settings follow MyGO sink_linux.go, 2b2ff53d.
use super::{
    Codec, Error,
    pipeline::{Pipeline, require},
    unsupported,
};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

pub(super) struct Candidate {
    pub name: &'static str,
    pub format: &'static str,
    settings: &'static str,
}
macro_rules! encoder {
    ($name:literal,$format:literal,$settings:literal) => {
        Candidate {
            name: $name,
            format: $format,
            settings: $settings,
        }
    };
}
const H264: &[Candidate] = &[
    encoder!("vah264enc", "NV12", "bitrate=%k key-int-max=%g"),
    encoder!("vaapih264enc", "NV12", "bitrate=%k keyframe-period=%g"),
    encoder!("nvh264enc", "NV12", "bitrate=%k gop-size=%g"),
    encoder!(
        "x264enc",
        "I420",
        "bitrate=%k key-int-max=%g speed-preset=medium"
    ),
    encoder!("openh264enc", "I420", "bitrate=%b gop-size=%g"),
];
const HEVC: &[Candidate] = &[
    encoder!("vah265enc", "NV12", "bitrate=%k key-int-max=%g"),
    encoder!("vaapih265enc", "NV12", "bitrate=%k keyframe-period=%g"),
    encoder!("nvh265enc", "NV12", "bitrate=%k gop-size=%g"),
    encoder!(
        "x265enc",
        "I420",
        "bitrate=%k key-int-max=%g speed-preset=medium"
    ),
];
const VP9: &[Candidate] = &[
    encoder!("vavp9enc", "NV12", "bitrate=%k key-int-max=%g"),
    encoder!(
        "vp9enc",
        "I420",
        "target-bitrate=%b keyframe-max-dist=%g end-usage=vbr deadline=1 cpu-used=4 row-mt=true"
    ),
];

impl Candidate {
    pub fn description(&self, bitrate: u64, gop: u64) -> String {
        format!(
            "{} {}",
            self.name,
            self.settings
                .replace("%k", &(bitrate / 1000).max(1).to_string())
                .replace("%b", &bitrate.to_string())
                .replace("%g", &gop.to_string())
        )
    }
    fn probe(&'static self, w: u32, h: u32) -> Result<(), String> {
        require(self.name).map_err(|e| e.to_string())?;
        type Cache = HashMap<(&'static str, u32, u32), Result<(), String>>;
        static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);
        CACHE.lock().unwrap().entry((self.name,w,h)).or_insert_with(||{
            let pipeline=Pipeline::new(&format!("videotestsrc num-buffers=2 ! video/x-raw,format={},width={w},height={h},framerate=30/1 ! {} ! fakesink",self.format,self.description(2_000_000,30))).map_err(|e|e.to_string())?;
            pipeline.start().map_err(|e|e.to_string())?;
            if pipeline.next(Some(gstreamer::ClockTime::from_seconds(10))).map_err(|e|e.to_string())? {Ok(())}else{Err("encoder probe timed out".into())}
        }).clone()
    }
}

pub(super) fn select(codec: Codec, w: u32, h: u32) -> Result<&'static Candidate, Error> {
    let options = match codec {
        Codec::H264 => H264,
        Codec::Hevc => HEVC,
        Codec::Vp9 => VP9,
        _ => {
            return Err(unsupported(format!(
                "GStreamer cannot encode {codec:?}; select FFmpeg"
            )));
        }
    };
    let mut errors = Vec::new();
    for e in options {
        match e.probe(w, h) {
            Ok(()) => return Ok(e),
            Err(err) => errors.push(format!("{}: {err}", e.name)),
        }
    }
    Err(unsupported(format!(
        "no working GStreamer encoder for {codec:?} at {w}x{h}: {}",
        errors.join("; ")
    )))
}

pub(super) fn audio(container: &str) -> Result<&'static str, Error> {
    let candidates: &[&str] = if container == "webm" {
        &["opusenc"]
    } else {
        &["fdkaacenc", "avenc_aac", "voaacenc", "faac"]
    };
    candidates
        .iter()
        .copied()
        .find(|name| require(name).is_ok())
        .ok_or_else(|| {
            unsupported(format!(
                "no GStreamer audio encoder for {container}: {}",
                candidates.join(", ")
            ))
        })
}
