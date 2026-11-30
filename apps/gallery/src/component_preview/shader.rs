//! Draw a WGSL effect on the canvas backend.
//! @family Materials

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    static PAINT: ShaderAsset = ShaderAsset::new(
        r#"
        fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
            return vec4<f32>(0.4 + 0.45 * uv.x, 0.25, 0.45 + 0.4 * uv.y, 1.0);
        }
    "#,
    );
    shader(cx, &PAINT).width(228.).height(126.).radius(16.);
}
