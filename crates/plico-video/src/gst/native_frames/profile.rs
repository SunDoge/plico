use super::*;
use std::{hint::black_box, time::Instant};

fn sample(info: &VideoInfo, data: Vec<u8>) -> gst::Sample {
    gst::Sample::builder()
        .caps(&info.to_caps().unwrap())
        .buffer(&gst::Buffer::from_slice(data))
        .build()
}

fn picture(decoder: &mut NativeFrames, input: &gst::Sample) -> GstreamerNv12Frame {
    let NativeFrame::Nv12(picture) = decoder.decode(input, &mut RgbaFrames::default()).unwrap()
    else {
        panic!("expected NV12")
    };
    picture
}

#[test]
#[ignore = "release benchmark"]
fn profile_native_frame_handoff() {
    gst::init().unwrap();
    for format in [VideoFormat::I420, VideoFormat::Nv12] {
        let info = VideoInfo::builder(format, 3840, 2160).build().unwrap();
        let inputs = [
            sample(&info, vec![42; info.size()]),
            sample(&info, vec![197; info.size()]),
        ];
        let mut decoder = NativeFrames::default();
        let mut latest = None;
        let mut timings = Vec::with_capacity(240);
        for index in 0..260 {
            let start = Instant::now();
            let frame = picture(&mut decoder, &inputs[index % 2]);
            let (y, uv) = frame.planes();
            black_box((y[0], uv[0]));
            if let Some(retired) = latest.replace(frame) {
                decoder.recycle(retired);
            }
            let elapsed = start.elapsed();
            if index >= 20 {
                timings.push(elapsed);
            }
        }
        timings.sort_unstable();
        eprintln!(
            "{format:?} handoff p50 {:?}, p95 {:?}",
            timings[120], timings[228]
        );
    }
}

#[test]
fn packed_frames_share_a_bounded_number_of_decoder_buffers() {
    gst::init().unwrap();
    let info = VideoInfo::builder(VideoFormat::Nv12, 16, 8)
        .build()
        .unwrap();
    let inputs: Vec<_> = (0..MAX_MAPPED_FRAMES + 2)
        .map(|byte| sample(&info, vec![byte as u8; info.size()]))
        .collect();
    let mut decoder = NativeFrames::default();
    let mut held: Vec<_> = inputs
        .iter()
        .take(MAX_MAPPED_FRAMES + 1)
        .map(|input| picture(&mut decoder, input))
        .collect();
    for (index, (frame, input)) in held.iter().zip(&inputs).enumerate() {
        let (luma, chroma) = frame.planes();
        let source = input.buffer().unwrap().map_readable().unwrap();
        let shared = index < MAX_MAPPED_FRAMES;
        assert_eq!(luma.as_ptr() == source.as_slice().as_ptr(), shared);
        assert_eq!(chroma.as_ptr() == source.as_slice()[128..].as_ptr(), shared);
        assert_eq!(luma, &[index as u8; 128]);
        assert_eq!(chroma, &[index as u8; 64]);
    }
    held.remove(0);
    let resumed = picture(&mut decoder, inputs.last().unwrap());
    assert!(resumed.pixels.mapped.is_some());
    assert_eq!(decoder.mapped.len(), MAX_MAPPED_FRAMES);
}

#[test]
fn padded_i420_packs_luma_and_interleaves_odd_chroma() {
    gst::init().unwrap();
    let info = VideoInfo::builder(VideoFormat::I420, 5, 3).build().unwrap();
    let mut data = vec![0xFF; info.size()];
    let [widths, heights] = [[5, 3, 3], [3, 2, 2]];
    for (index, &byte) in [20, 70, 130].iter().enumerate() {
        for row in 0..heights[index] {
            let offset = info.offset()[index] + row * info.stride()[index] as usize;
            data[offset..offset + widths[index]].fill(byte);
        }
    }
    let frame = picture(&mut NativeFrames::default(), &sample(&info, data));
    let (luma, chroma) = frame.planes();
    assert!(frame.pixels.mapped.is_none());
    assert_eq!(luma, &[20; 15]);
    assert_eq!(chroma, [70, 130].repeat(6));
}
