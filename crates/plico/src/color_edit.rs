//! Color conversion shared by the authored and retained pickers.

/// The colors a picker offers, named for assistive technology (MyGO's
/// swatch list).
pub const SWATCHES: [(&str, &str, u32); 12] = [
    ("color-swatch-red", "Red", 0xef4444),
    ("color-swatch-orange", "Orange", 0xf97316),
    ("color-swatch-yellow", "Yellow", 0xeab308),
    ("color-swatch-green", "Green", 0x22c55e),
    ("color-swatch-teal", "Teal", 0x14b8a6),
    ("color-swatch-blue", "Blue", 0x3b82f6),
    ("color-swatch-indigo", "Indigo", 0x6366f1),
    ("color-swatch-purple", "Purple", 0xa855f7),
    ("color-swatch-pink", "Pink", 0xec4899),
    ("color-swatch-brown", "Brown", 0x92400e),
    ("color-swatch-gray", "Gray", 0x71717a),
    ("color-swatch-black", "Black", 0x000000),
];

/// A color as hue (0..360), saturation, brightness and opacity (0..1). MyGO keeps the
/// hue of grays so the picker does not forget it; this type does the same.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hsva {
    pub h: f64,
    pub s: f64,
    pub v: f64,
    pub a: f64,
}

impl Hsva {
    pub fn from_rgba(rgba: u32) -> Self {
        let [r, g, b, a] = rgba.to_be_bytes().map(|v| f64::from(v) / 255.);
        let high = r.max(g).max(b);
        let low = r.min(g).min(b);
        let delta = high - low;
        let mut hue = if delta == 0. {
            0.
        } else if high == r {
            60. * ((g - b) / delta).rem_euclid(6.)
        } else if high == g {
            60. * ((b - r) / delta + 2.)
        } else {
            60. * ((r - g) / delta + 4.)
        };
        if hue < 0. {
            hue += 360.;
        }
        let saturation = if high > 0. { delta / high } else { 0. };
        Self {
            h: hue,
            s: saturation,
            v: high,
            a,
        }
    }

    pub fn rgba(self) -> u32 {
        let chroma = self.v * self.s;
        let h = self.h.rem_euclid(360.) / 60.;
        let x = chroma * (1. - (h.rem_euclid(2.) - 1.).abs());
        let (r, g, b) = match h {
            h if h < 1. => (chroma, x, 0.),
            h if h < 2. => (x, chroma, 0.),
            h if h < 3. => (0., chroma, x),
            h if h < 4. => (0., x, chroma),
            h if h < 5. => (x, 0., chroma),
            _ => (chroma, 0., x),
        };
        let m = self.v - chroma;
        u32::from_be_bytes([
            channel(r + m),
            channel(g + m),
            channel(b + m),
            channel(self.a),
        ])
    }
}

fn channel(value: f64) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}

pub fn hex_of(rgba: u32) -> String {
    if rgba & 255 == 255 {
        format!("#{:06x}", rgba >> 8)
    } else {
        format!("#{rgba:08x}")
    }
}

pub fn parse_hex(value: &str) -> Option<u32> {
    let value = value.trim();
    let value = value.strip_prefix('#').unwrap_or(value);
    if !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let digits = u32::from_str_radix(value, 16).ok()?;
    match value.len() {
        3 | 4 => {
            let rgba = if value.len() == 3 {
                (digits << 4) | 15
            } else {
                digits
            };
            let expanded = [12, 8, 4, 0].map(|shift| ((rgba >> shift) & 15) as u8 * 17);
            Some(u32::from_be_bytes(expanded))
        }
        6 => Some((digits << 8) | 255),
        8 => Some(digits),
        _ => None,
    }
}
