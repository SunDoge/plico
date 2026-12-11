use kurbo::{Affine, Rect};
use peniko::{BrushRef, Fill};
use plico_renderer::{Scene, ShaderEffectSource};

pub fn fill_rect<'a>(
    scene: &mut Scene,
    brush: impl Into<BrushRef<'a>>,
    [x0, y0, x1, y1]: [f64; 4],
) {
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        brush,
        None,
        &Rect::new(x0, y0, x1, y1),
    );
}

#[allow(dead_code, reason = "test binaries use only the fixtures they need")]
pub fn clip_rect(scene: &mut Scene, [x0, y0, x1, y1]: [f64; 4]) {
    scene.push_clip_layer(Affine::IDENTITY, &Rect::new(x0, y0, x1, y1));
}

pub fn backdrop_copy() -> ShaderEffectSource {
    ShaderEffectSource::with_backdrop(
        "fn plico_effect(uv: vec2f) -> vec4f { return plico_backdrop_at(uv); }",
        true,
    )
    .unwrap()
}
