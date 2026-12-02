use gif::{DisposalMethod, Encoder, Frame, Repeat};
use plico_video::FramePlayer;
use std::{borrow::Cow, time::Duration};

fn encode_frame(
    encoder: &mut Encoder<&mut Vec<u8>>,
    left: u16,
    pixels: &[u8],
    delay: u16,
    dispose: DisposalMethod,
    transparent: Option<u8>,
) {
    encoder
        .write_frame(&Frame {
            width: pixels.len() as u16,
            height: 1,
            left,
            buffer: Cow::Borrowed(pixels),
            delay,
            dispose,
            transparent,
            ..Frame::default()
        })
        .unwrap();
}
fn animation() -> Vec<u8> {
    let mut data = Vec::new();
    {
        let mut encoder = Encoder::new(
            &mut data,
            3,
            1,
            &[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255],
        )
        .unwrap();
        encoder.set_repeat(Repeat::Infinite).unwrap();
        encode_frame(&mut encoder, 0, &[0, 0, 0], 0, DisposalMethod::Keep, None);
        encode_frame(
            &mut encoder,
            0,
            &[1, 3],
            1,
            DisposalMethod::Background,
            Some(3),
        );
        encode_frame(&mut encoder, 1, &[2, 2], 2, DisposalMethod::Previous, None);
        encode_frame(&mut encoder, 0, &[3], 5, DisposalMethod::Keep, None);
    }
    data
}
const R: [u8; 4] = [255, 0, 0, 255];
const G: [u8; 4] = [0, 255, 0, 255];
const B: [u8; 4] = [0, 0, 255, 255];
const W: [u8; 4] = [255, 255, 255, 255];
const CLEAR: [u8; 4] = [0; 4];
#[test]
fn gif_clock_disposal_and_seek() {
    let mut player = FramePlayer::from_gif(&animation()).unwrap();
    let ms = Duration::from_millis;
    assert_eq!(player.duration(), Some(ms(270)));
    assert!(!player.looping());
    assert_eq!(player.image().dimensions(), [3, 1]);
    assert_eq!(player.image().pixels(), [R, R, R].concat());
    assert_eq!(player.advance(ms(0), true, false), Some(ms(100)));
    assert_eq!(player.advance(ms(100), true, false), Some(ms(200)));
    assert_eq!(player.image().pixels(), [G, R, R].concat());
    let frozen = player.image().clone();
    player.seek(ms(100));
    assert!(std::ptr::eq(frozen.pixels(), player.image().pixels()));
    player.advance(ms(100), true, false);
    player.advance(ms(200), true, false);
    assert_eq!(player.image().pixels(), [CLEAR, B, B].concat());
    player.advance(ms(220), true, false);
    assert_eq!(player.image().pixels(), [W, CLEAR, R].concat());
    assert_eq!(player.advance(ms(270), true, false), None);
    assert!(player.ended());
    player.seek(ms(150));
    assert_eq!(player.image().pixels(), frozen.pixels());
    player.seek(ms(260));
    assert_eq!(player.image().pixels(), [W, CLEAR, R].concat());
    player.set_loop(true);
    player.advance(ms(300), true, false);
    player.advance(ms(310), true, false);
    assert_eq!(player.image().pixels(), [R, R, R].concat());
}
#[test]
fn gif_only_plays_complete_frames_and_handles_missing_screen_size() {
    let bytes = animation();
    let ms = Duration::from_millis;
    for (clip, duration) in [
        (&bytes[..bytes.len() - 1], 270),
        (&bytes[..bytes.len() - 3], 220),
    ] {
        assert_eq!(
            FramePlayer::from_gif(clip).unwrap().duration(),
            Some(ms(duration))
        );
    }
    assert!(FramePlayer::from_gif(&bytes[..24]).is_err());
    assert!(FramePlayer::from_gif(b"GIF89a, not enough").is_err());
    let mut no_screen = bytes.clone();
    no_screen[6..10].fill(0);
    assert_eq!(
        FramePlayer::from_gif(&no_screen)
            .unwrap()
            .image()
            .dimensions(),
        [3, 1]
    );
    let mut too_large = bytes;
    too_large[6..10].fill(255);
    assert!(FramePlayer::from_gif(&too_large).is_err());
}
#[test]
fn gif_missing_palette_entries_are_opaque_black() {
    for local in [true, false] {
        let red_green = [255, 0, 0, 0, 255, 0];
        let mut bytes = Vec::new();
        {
            let mut encoder =
                Encoder::new(&mut bytes, 4, 1, if local { &[] } else { &red_green }).unwrap();
            encoder
                .write_frame(&Frame {
                    width: 4,
                    height: 1,
                    palette: local.then(|| red_green.to_vec()),
                    buffer: Cow::Borrowed(&[0, 1, 2, 3]),
                    ..Frame::default()
                })
                .unwrap();
        }
        let p = FramePlayer::from_gif(&bytes).unwrap();
        assert_eq!(
            p.image().pixels(),
            [R, G, [0, 0, 0, 255], [0, 0, 0, 255]].concat()
        );
    }
}
