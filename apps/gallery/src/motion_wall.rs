//! Interactive specimens driven by a common clock and independent phases.
mod retained;
use plico::{Color, ImageAsset};

const PERIOD: f32 = 12.;
const GAP: f32 = 10.;
static PHOTOS: [ImageAsset; 3] = [
    ImageAsset::new(include_bytes!("../../framebank/assets/coast.jpg")),
    ImageAsset::new(include_bytes!("../../framebank/assets/alpine.jpg")),
    ImageAsset::new(include_bytes!("../../framebank/assets/desert.jpg")),
];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct MotionWall {
    pub presentation: bool,
    autoplay: bool,
}

impl Default for MotionWall {
    fn default() -> Self {
        Self {
            presentation: false,
            autoplay: true,
        }
    }
}

#[derive(Clone, Copy)]
struct Look {
    canvas: Color,
    card: Color,
    ink: Color,
    muted: Color,
    soft: Color,
    accent: Color,
    coral: Color,
}

impl Look {
    fn new(dark: bool) -> Self {
        let rgb = Color::Literal;
        if dark {
            Self {
                canvas: rgb(0x131b21),
                card: rgb(0x1d2830),
                ink: rgb(0xecf5f4),
                muted: rgb(0xa3b6ba),
                soft: rgb(0x2b3b43),
                accent: rgb(0x9caeff),
                coral: rgb(0xff91a6),
            }
        } else {
            Self {
                canvas: rgb(0xedede9),
                card: rgb(0xffffff),
                ink: rgb(0x191b22),
                muted: rgb(0x535767),
                soft: rgb(0xf0f0f3),
                accent: rgb(0x3152da),
                coral: rgb(0xcb3956),
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Frame {
    time: Option<f32>,
    look: Look,
}

impl Frame {
    fn phase(self, offset: f32, period: f32) -> Option<f32> {
        self.time
            .map(|time| (time + offset).rem_euclid(period) / period)
    }

    fn show(self, offset: f32, period: f32) -> bool {
        self.phase(offset, period)
            .is_some_and(|p| p > 0.35 && p < 0.80)
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn swell(phase: f32) -> f32 {
    smooth(phase * 4.) * smooth((1. - phase) * 4.)
}
