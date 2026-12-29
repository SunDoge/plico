//! Pixel readback helpers shared by unit and integration tests.
use super::{Draw, Renderer};
use kurbo::{Affine, Rect};
use peniko::{BrushRef, Color};
use plico_renderer::{Scene, ShaderEffect, ShaderEffectId, ShaderEffectSource};

/// Compile fixture bodies through the same prelude as application effects.
#[track_caller]
fn shader(body: &str, backdrop: bool) -> ShaderEffectSource {
    let source = format!("fn plico_effect(uv: vec2f) -> vec4f {{ {body} }}");
    ShaderEffectSource::with_backdrop(&source, backdrop).unwrap()
}

#[track_caller]
pub fn backdrop_shader(body: &str) -> ShaderEffectSource {
    shader(body, true)
}

#[track_caller]
pub fn effect_shader(body: &str) -> ShaderEffectSource {
    shader(body, false)
}

pub fn backdrop_copy() -> ShaderEffectSource {
    backdrop_shader("return plico_backdrop_at(uv);")
}

pub fn fixed_liquid_glass() -> ShaderEffectSource {
    ShaderEffectSource::try_from(plico::materials::liquid_glass_shader().prefilter_backdrop(10.))
        .unwrap()
}

/// An independent effect at 1× with no time or custom parameters.
pub fn static_effect(source: ShaderEffectSource, size: [f32; 2]) -> ShaderEffect {
    ShaderEffect::new(ShaderEffectId::new(), source, size, 1., 0., [].into())
}

/// Scene recipes express corners as [left, top, right, bottom], in DIPs.
pub trait SceneFixture {
    fn fill_rect<'a>(&mut self, brush: impl Into<BrushRef<'a>>, bounds: [f64; 4]) {
        self.fill_scaled(1., brush, bounds);
    }
    fn fill_scaled<'a>(&mut self, scale: f64, brush: impl Into<BrushRef<'a>>, bounds: [f64; 4]);
    fn clip_rect(&mut self, bounds: [f64; 4]);

    fn fill_rgb(&mut self, [r, g, b]: [u8; 3], bounds: [f64; 4]) {
        self.fill_rect(Color::from_rgb8(r, g, b), bounds);
    }

    fn fill_rgba(&mut self, [r, g, b, a]: [u8; 4], bounds: [f64; 4]) {
        self.fill_rect(Color::from_rgba8(r, g, b, a), bounds);
    }
}

impl SceneFixture for Scene {
    fn fill_scaled<'a>(
        &mut self,
        scale: f64,
        brush: impl Into<BrushRef<'a>>,
        [x0, y0, x1, y1]: [f64; 4],
    ) {
        self.fill_transformed(Affine::scale(scale), brush, &Rect::new(x0, y0, x1, y1));
    }
    fn clip_rect(&mut self, [x0, y0, x1, y1]: [f64; 4]) {
        self.push_clip(&Rect::new(x0, y0, x1, y1));
    }
}

// Do not dump multi-megabyte frame buffers on failure. Always compare the
// length and every byte, and report the first differing pixel and channel.
macro_rules! assert_pixels {
    ($actual:expr, $expected:expr, $tolerance:expr $(,)?) => {
        $crate::render_fixture::assert_pixels!($actual, $expected, $tolerance, "pixels")
    };
    ($actual:expr, $expected:expr, $tolerance:expr, $($message:tt)+) => {
        $crate::render_fixture::assert_pixels_within(
            &$actual, &$expected, $tolerance, format_args!($($message)+)
        )
    };
}
pub(crate) use assert_pixels;

#[track_caller]
pub fn assert_pixels_within(
    actual: &[u8],
    expected: &[u8],
    tolerance: u8,
    context: std::fmt::Arguments<'_>,
) {
    if tolerance == 0 && actual == expected {
        return;
    }
    assert_eq!(actual.len(), expected.len(), "{context}");
    if let Some((byte, (actual, expected))) = actual
        .iter()
        .zip(expected)
        .enumerate()
        .find(|(_, (actual, expected))| actual.abs_diff(**expected) > tolerance)
    {
        panic!(
            "{context}: pixel {}, channel {}: {actual} != {expected} (tolerance {tolerance})",
            byte / 4,
            byte % 4
        );
    }
}

/// Contrast for fixtures where each edit inverts one foreground or backdrop.
pub fn white_if(light: bool) -> Color {
    if light { Color::WHITE } else { Color::BLACK }
}

/// Test-only readbacks. Keep the renderer as the receiver so an oracle
/// and an incremental render can use the same fixture without swapping them.
pub trait RenderFixture {
    #[track_caller]
    fn render_draws(&mut self, draws: &[Draw<'_>], size: [u32; 2], background: [f32; 4])
    -> Vec<u8>;

    #[track_caller]
    fn read_scene(
        &mut self,
        scene: &Scene,
        size: [u32; 2],
        background: [f32; 4],
        incremental: bool,
    ) -> Vec<u8>;

    #[track_caller]
    fn render_against(&mut self, scene: &Scene, size: [u32; 2], background: [f32; 4]) -> Vec<u8> {
        self.read_scene(scene, size, background, false)
    }

    #[track_caller]
    fn render_full(&mut self, scene: &Scene, size: [u32; 2]) -> Vec<u8> {
        self.render_against(scene, size, [0.; 4])
    }

    #[track_caller]
    fn render_incremental(&mut self, scene: &Scene, size: [u32; 2]) -> Vec<u8> {
        self.read_scene(scene, size, [0.; 4], true)
    }

    /// Compare every byte, returning the incremental frame for pixel-specific assertions.
    #[track_caller]
    fn assert_replay(
        &mut self,
        full: &mut Renderer,
        scene: &Scene,
        size: [u32; 2],
        background: [f32; 4],
        frame: impl std::fmt::Debug,
    ) -> Vec<u8> {
        let actual = self.read_scene(scene, size, background, true);
        let expected = full.render_against(scene, size, background);
        assert_pixels!(actual, expected, 0, "frame {frame:?}");
        actual
    }

    #[track_caller]
    fn render_on_white(&mut self, scene: &Scene, size: [u32; 2], incremental: bool) -> Vec<u8> {
        self.read_scene(scene, size, [1.; 4], incremental)
    }
}

impl RenderFixture for Renderer {
    fn render_draws(
        &mut self,
        draws: &[Draw<'_>],
        size: [u32; 2],
        background: [f32; 4],
    ) -> Vec<u8> {
        self.render_items(draws, size, background, 0.).unwrap()
    }

    fn read_scene(
        &mut self,
        scene: &Scene,
        size: [u32; 2],
        background: [f32; 4],
        incremental: bool,
    ) -> Vec<u8> {
        self.render_scene(scene, size, background, incremental)
            .unwrap()
    }
}

/// Use inside parameter sweeps that deliberately start with empty caches.
#[track_caller]
pub fn fresh_renderer() -> Renderer {
    pollster::block_on(Renderer::new()).unwrap()
}

#[track_caller]
pub fn renderer_pair() -> (Renderer, Renderer) {
    (fresh_renderer(), fresh_renderer())
}

/// Exercise the native text service when the renderer was built with one.
/// An available backend that fails to initialize must still fail the test.
#[track_caller]
pub fn configure_native_text(
    renderer: &mut Renderer,
    text: &mut plico_renderer::TextContext,
    scale: f64,
) -> bool {
    #[cfg(native_text)]
    {
        renderer.configure_text(text, scale).unwrap();
        true
    }
    #[cfg(not(native_text))]
    {
        let _ = (renderer, text, scale);
        false
    }
}

/// Compare full and viewport-only glyph recording for the same long layout.
pub fn glyph_window_counts(
    text: &mut plico_renderer::TextContext,
    count: fn(&Scene) -> usize,
) -> (usize, usize) {
    use plico_renderer::{PaintContext, text::ParagraphRequest};
    let layout = text.layout_portable(ParagraphRequest {
        color: [200, 40, 30, 255],
        width: Some(408.),
        ..text.text_request("Plico café 漢字 🙂 ".repeat(25_000).into(), 13.)
    });
    let mut draw = |windowed| {
        let mut paint = PaintContext::new(440., 240., 1., text).clipped(0.);
        if windowed {
            paint.draw_text_layout_in_viewport(&layout, [16., 0.]);
        } else {
            paint.draw_text_layout(&layout, [16., 0.]);
        }
        paint.finish().flattened()
    };
    (count(&draw(false)), count(&draw(true)))
}
