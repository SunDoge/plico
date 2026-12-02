use plico_video::FramePlayer;
use png::{BlendOp, ColorType, DisposeOp, Encoder};
use std::time::Duration;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const CLEAR: [u8; 4] = [0; 4];

fn clip() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut e = Encoder::new(&mut bytes, 3, 1);
        e.set_color(ColorType::Rgba);
        e.set_animated(4, 0).unwrap();
        e.set_sep_def_img(true).unwrap();
        let mut w = e.write_header().unwrap();
        w.write_image_data(&[BLUE, BLUE, BLUE].concat()).unwrap();
        for (left, pixels, delay, disposal, blend) in [
            (
                0,
                &[RED, RED, RED][..],
                (1, 100),
                DisposeOp::None,
                BlendOp::Source,
            ),
            (
                0,
                &[[0, 0, 255, 128], CLEAR][..],
                (1, 4),
                DisposeOp::Previous,
                BlendOp::Over,
            ),
            (
                1,
                &[GREEN, CLEAR][..],
                (3, 0),
                DisposeOp::Background,
                BlendOp::Source,
            ),
            (2, &[BLUE][..], (1, 60), DisposeOp::None, BlendOp::Over),
        ] {
            w.set_frame_dimension(pixels.len() as u32, 1).unwrap();
            w.set_frame_position(left, 0).unwrap();
            w.set_frame_delay(delay.0, delay.1).unwrap();
            w.set_dispose_op(disposal).unwrap();
            w.set_blend_op(blend).unwrap();
            w.write_image_data(&pixels.concat()).unwrap();
        }
    }
    bytes
}
#[test]
fn apng_poster_composition_and_fractional_timing() {
    let ms = Duration::from_millis;
    let mut player = FramePlayer::from_apng(&clip()).unwrap();
    assert_eq!(
        player.duration(),
        Some(ms(380) + Duration::from_nanos(16_666_666))
    );
    assert!(!player.looping());
    assert_eq!(player.image().pixels(), [RED, RED, RED].concat());
    assert_eq!(player.advance(ms(0), true, false), Some(ms(100)));
    player.advance(ms(100), true, false);
    assert_eq!(
        player.image().pixels(),
        [[127, 0, 128, 255], RED, RED].concat()
    );
    let previous = player.image().clone();
    player.seek(ms(250));
    assert!(std::ptr::eq(previous.pixels(), player.image().pixels()));
    player.seek(ms(350));
    assert_eq!(player.image().pixels(), [RED, GREEN, CLEAR].concat());
    player.seek(ms(380));
    assert_eq!(player.image().pixels(), [RED, CLEAR, BLUE].concat());
    player.seek(ms(100));
    assert_eq!(player.image().pixels(), previous.pixels());
    player.seek(Duration::MAX);
    assert!(player.ended());
}
#[test]
fn apng_static_palette_transparency_and_invalid_input() {
    let mut data = Vec::new();
    {
        let mut e = Encoder::new(&mut data, 2, 1);
        e.set_color(ColorType::Indexed);
        e.set_palette(&[1, 2, 3, 90, 100, 110]);
        e.set_trns(&[128, 255]);
        e.write_header().unwrap().write_image_data(&[0, 1]).unwrap();
    }
    let player = FramePlayer::from_apng(&data).unwrap();
    assert_eq!(player.image().pixels(), [1, 2, 3, 128, 90, 100, 110, 255]);
    assert_eq!(player.duration(), Some(Duration::from_millis(100)));
    assert!(FramePlayer::from_apng(&data[..25]).is_err());
    assert!(FramePlayer::from_apng(b"GIF89a").is_err());
}
#[test]
fn apng_included_first_frame_previous_clears() {
    let mut bytes = Vec::new();
    {
        let mut e = Encoder::new(&mut bytes, 2, 1);
        e.set_color(ColorType::Rgba);
        e.set_animated(2, 1).unwrap();
        let mut w = e.write_header().unwrap();
        w.set_dispose_op(DisposeOp::Previous).unwrap();
        w.write_image_data(&[RED, RED].concat()).unwrap();
        w.set_frame_dimension(1, 1).unwrap();
        w.write_image_data(&BLUE).unwrap();
    }
    let mut player = FramePlayer::from_apng(&bytes).unwrap();
    assert_eq!(player.image().pixels(), [RED, RED].concat());
    player.seek(Duration::MAX);
    assert_eq!(player.image().pixels(), [BLUE, CLEAR].concat());
}
#[test]
fn apng_deferred_decode_error_leaves_good_frame_and_allows_rewind() {
    let mut bytes = clip();
    // Change the last fdAT's zlib header and update the chunk checksum.
    let tag = bytes.windows(4).rposition(|p| p == b"fdAT").unwrap();
    let len = u32::from_be_bytes(bytes[tag - 4..tag].try_into().unwrap()) as usize;
    bytes[tag + 8] = 0;
    let end = tag + 4 + len;
    let crc = crc32fast::hash(&bytes[tag..end]);
    bytes[end..end + 4].copy_from_slice(&crc.to_be_bytes());
    let mut player = FramePlayer::from_apng(&bytes).unwrap();
    player.advance(Duration::ZERO, true, false);
    player.seek(Duration::from_millis(350));
    let good = player.image().clone();
    player.advance(Duration::ZERO, true, false);
    assert!(
        player
            .advance(Duration::from_millis(30), true, false)
            .is_none()
    );
    assert!(player.error().is_some() && player.ended());
    assert!(std::ptr::eq(good.pixels(), player.image().pixels()));
    player.seek(Duration::ZERO);
    assert!(player.error().is_none());
    assert_eq!(player.image().pixels(), [RED, RED, RED].concat());
}

#[test]
fn apng_over_two_translucent_pixels_and_invalid_sizes() {
    let mut bytes = Vec::new();
    {
        let mut enc = Encoder::new(&mut bytes, 2, 1);
        enc.set_color(ColorType::Rgba);
        enc.set_animated(2, 0).unwrap();
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[255, 0, 0, 128, 255, 0, 0, 0]).unwrap();
        w.set_blend_op(BlendOp::Over).unwrap();
        w.write_image_data(&[0, 0, 255, 128, 0, 255, 0, 0]).unwrap();
    }
    let mut player = FramePlayer::from_apng(&bytes).unwrap();
    assert_eq!(player.image().pixels(), [255, 0, 0, 128, 0, 0, 0, 0]);
    player.seek(Duration::MAX);
    assert_eq!(player.image().pixels(), [85, 0, 170, 192, 0, 0, 0, 0]);
    for width in [0u32, u32::MAX] {
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        let crc = crc32fast::hash(&bytes[12..29]);
        bytes[29..33].copy_from_slice(&crc.to_be_bytes());
        assert!(FramePlayer::from_apng(&bytes).is_err());
    }
}
