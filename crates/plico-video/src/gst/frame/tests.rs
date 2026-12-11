use super::*;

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
