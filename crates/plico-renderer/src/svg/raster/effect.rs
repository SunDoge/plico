//! Coverage-only convolutions. Keep alpha in one channel until the last blend.
use resvg::tiny_skia::{
    BlendMode, ColorU8, IntRect, Pixmap, PixmapPaint, PremultipliedColorU8, Rect, Transform,
};

pub(super) struct Effect {
    pub offset: [f32; 2],
    pub sigma: [f32; 2],
    pub composite: Composite,
}

#[derive(Clone, Copy)]
pub(super) enum Composite {
    Alpha,
    DropShadow {
        rgba: [u8; 4],
        linear: bool,
    },
    Edge {
        shadow: bool,
        gain: u8,
        tint: [u8; 3],
        opacity: f32,
    },
}

impl Effect {
    /// Resolve primitive units once. Bound the scalar kernels and integer offsets
    /// before allocating scratch space or doing index arithmetic.
    pub fn scaled(mut self, transform: Transform) -> Option<Self> {
        let (sx, sy) = transform.get_scale();
        for (i, scale) in [sx, sy].into_iter().enumerate() {
            self.offset[i] = (self.offset[i] * scale).trunc();
            self.sigma[i] *= scale;
            if !(0. ..=256.).contains(&self.sigma[i])
                || !(-4096. ..=4096.).contains(&self.offset[i])
            {
                return None;
            }
        }
        Some(self)
    }

    /// Keep the input and its shifted copy, with room for antialiasing and
    /// the blur kernel, inside the original filter region.
    pub fn region(&self, ink: Rect, w: u32, h: u32) -> Option<IntRect> {
        let [dx, dy] = self.offset;
        let [px, py] = self.sigma.map(|s| (s * 4.).ceil() + 2.);
        Rect::from_ltrb(
            ink.left() - px + dx.min(0.),
            ink.top() - py + dy.min(0.),
            ink.right() + px + dx.max(0.),
            ink.bottom() + py + dy.max(0.),
        )?
        .round_out()?
        .intersect(&IntRect::from_xywh(0, 0, w, h)?)
    }

    pub fn apply(&self, layer: &mut Pixmap) -> Option<()> {
        let [dx, dy] = self.offset.map(|x| x as i32);
        let (w, h) = (layer.width(), layer.height());
        let mut alpha = match self.composite {
            // The edge graph offsets before blurring, feDropShadow afterwards.
            Composite::Edge { gain, .. } => shifted_coverage(layer, dx, dy, gain),
            _ => layer.pixels().iter().map(|p| p.alpha()).collect(),
        };
        super::blur::apply(&mut alpha, w as usize, self.sigma[0], self.sigma[1]);
        match self.composite {
            Composite::Alpha => {
                for (dst, a) in layer.pixels_mut().iter_mut().zip(alpha) {
                    *dst = PremultipliedColorU8::from_rgba(0, 0, 0, a).unwrap();
                }
            }
            Composite::DropShadow { rgba, linear } => {
                super::shadow::apply(layer, &alpha, rgba, linear, dx, dy)?;
            }
            Composite::Edge {
                shadow,
                gain,
                tint: [r, g, b],
                opacity,
            } => {
                let mut tint = Pixmap::new(w, h)?;
                for ((dst, src), blurred) in
                    tint.pixels_mut().iter_mut().zip(layer.pixels()).zip(alpha)
                {
                    let hard = src.alpha().saturating_mul(gain);
                    // Keep resvg's quantization between feComposite and feColorMatrix.
                    let a = if shadow {
                        ((u16::from(blurred) * (255 - u16::from(hard)) + 127) / 255) as u8
                    } else {
                        ((f32::from(hard) / 255. - f32::from(blurred) / 255.).max(0.) * 255.) as u8
                    };
                    let a = (f32::from(a) / 255. * opacity * 255.) as u8;
                    *dst = ColorU8::from_rgba(r, g, b, a).premultiply();
                }
                let paint = PixmapPaint {
                    blend_mode: if shadow {
                        BlendMode::DestinationOver
                    } else {
                        BlendMode::Overlay
                    },
                    ..Default::default()
                };
                layer.draw_pixmap(0, 0, tint.as_ref(), &paint, Transform::identity(), None);
            }
        }
        Some(())
    }
}

fn shifted_coverage(layer: &Pixmap, dx: i32, dy: i32, gain: u8) -> Vec<u8> {
    let w = layer.width() as usize;
    let mut alpha = vec![0; layer.pixels().len()];
    let span = w.saturating_sub(dx.unsigned_abs() as usize);
    if span == 0 {
        return alpha;
    }
    let source = layer.pixels().chunks_exact(w).skip((-dy).max(0) as usize);
    let target = alpha.chunks_exact_mut(w).skip(dy.max(0) as usize);
    for (src, dst) in source.zip(target) {
        let src = &src[(-dx).max(0) as usize..][..span];
        let dst = &mut dst[dx.max(0) as usize..][..span];
        for (p, out) in src.iter().zip(dst) {
            *out = p.alpha().saturating_mul(gain);
        }
    }
    alpha
}
