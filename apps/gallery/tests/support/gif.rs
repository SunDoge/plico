use std::sync::Arc;

use image::{
    Delay, Frame, Rgba, RgbaImage,
    codecs::gif::{GifEncoder, Repeat},
};
use plico_renderer::animated_image::{AnimatedImage, AnimationLimits};

pub(crate) fn animated_gif(size: [u32; 2], colors: [[u8; 4]; 2]) -> Arc<AnimatedImage> {
    let [width, height] = size;
    let mut bytes = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut bytes);
        encoder.set_repeat(Repeat::Infinite).unwrap();
        for color in colors {
            encoder
                .encode_frame(Frame::from_parts(
                    RgbaImage::from_pixel(width, height, Rgba(color)),
                    0,
                    0,
                    Delay::from_numer_denom_ms(100, 1),
                ))
                .unwrap();
        }
    }
    Arc::new(AnimatedImage::decode_gif(&bytes, AnimationLimits::default()).unwrap())
}
