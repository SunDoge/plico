use super::*;
use std::{hint::black_box, time::Instant};

fn sample(width: i32, height: i32, byte: u8) -> gst::Sample {
    let caps = gst::Caps::builder("video/x-raw")
        .field("format", "RGBA")
        .field("width", width)
        .field("height", height)
        .build();
    let buffer = gst::Buffer::from_mut_slice(vec![byte; (width * height * 4) as usize]);
    gst::Sample::builder().caps(&caps).buffer(&buffer).build()
}

#[test]
#[ignore = "release benchmark"]
fn profile_rgba_frame_handoff() {
    gst::init().unwrap();
    for (width, height) in [(1920, 1080), (3840, 2160)] {
        let samples = [sample(width, height, 42), sample(width, height, 197)];
        let mut decoder = RgbaFrames::default();
        let mut latest: Option<GstreamerFrame> = None;
        let mut retained: Option<GstreamerFrame> = None;
        let mut timings = Vec::with_capacity(240);
        for frame in 0..260 {
            let start = Instant::now();
            let next = decoder.decode(&samples[frame % 2]).unwrap();
            let retired = latest.replace(next);
            let elapsed = start.elapsed();
            if frame >= 20 {
                timings.push(elapsed);
            }
            black_box(&retained);
            if let Some(frame) = std::mem::replace(&mut retained, retired) {
                decoder.recycle(frame.image);
            }
        }
        timings.sort_unstable();
        eprintln!(
            "{width}x{height} handoff p50 {:?}, p95 {:?}",
            timings[120], timings[228],
        );
    }
}

#[test]
fn reclaims_only_unshared_frames_and_renegotiates_dimensions() {
    gst::init().unwrap();
    let mut decoder = RgbaFrames::default();
    let dim = sample(16, 8, 42);
    let first = decoder.decode(&dim).unwrap().image;
    let pointer = first.pixels().as_ptr();
    let blob = first.pixel_blob();
    decoder.recycle(first);

    let next = decoder.decode(&sample(16, 8, 197)).unwrap().image;
    assert_ne!(next.pixels().as_ptr(), pointer);
    assert_eq!(blob.data()[0], 42);
    drop(blob);
    let reused = decoder.decode(&sample(16, 8, 150)).unwrap().image;
    assert_eq!(reused.pixels().as_ptr(), pointer);
    assert!(reused.pixels().iter().all(|&value| value == 150));
    assert!(next.pixels().iter().all(|&value| value == 197));

    decoder.recycle(reused);
    let larger = decoder.decode(&sample(32, 8, 23)).unwrap().image;
    assert_eq!(larger.dimensions(), [32, 8]);
    assert_eq!(larger.pixels(), &[23; 32 * 8 * 4]);
    assert!(decoder.retired.is_empty());
}
